# AGENTS.md

Shared developer and AI-agent guide for `oxymobi` (a pure-Rust port of [`bfabiszewski/libmobi`](https://github.com/bfabiszewski/libmobi)).

## Overview & Architecture

- **Package / Crate**: Cargo package `oxymobi`, library target `mobi` (`rlib`, `staticlib`, `cdylib`) producing `libmobi.rlib`, `libmobi.a`, and `libmobi.so` / `mobi.dll` / `libmobi.dylib`.
- **Toolchain & Edition**: Rust **Edition 2024**, **zero external crate dependencies** (`[dependencies]` in `Cargo.toml` must stay empty; `std` + OS/libc FFI only).
- **License**: `LGPL-3.0-or-later` (see `COPYING`). Preserve attribution to `bfabiszewski/libmobi` and Alexander Pukall (PC1).
- **Layout**: Mirrors `bfabiszewski/libmobi`:
  - `src/` — core Rust library modules + C header & ABI layer
  - `tools/` — CLI binaries (`mobitool`, `mobidrm`, `mobimeta`) sharing `tools/common.rs`
  - `tests/` — integration tests (`c_abi.rs`, `markup_md5.rs`, `rawml_md5.rs`)

## Module Map

| Area | Files | Responsibility |
| --- | --- | --- |
| Entry & core types | `src/lib.rs`, `src/error.rs`, `src/types.rs`, `src/debug.rs` | Public Rust API re-exports, `MobiError` (`MOBI_RET` codes 1–16), domain structs/enums, debug macro |
| Primitives | `src/buffer.rs`, `src/miniz.rs`, `src/sha1.rs`, `src/randombytes.rs`, `src/compression.rs` | Big-endian/varlen buffer IO, RFC 1950/1951 inflate, SHA-1, OS CSPRNG (`/dev/urandom` / `BCryptGenRandom`), PalmDOC LZ77 & HUFF/CDIC |
| Container & metadata | `src/read.rs`, `src/write.rs`, `src/util.rs`, `src/meta.rs`, `src/encryption.rs` | PDB/Record0/MOBI/EXTH/FDST IO, CP1252↔UTF-8, locale/EXTH tables, CRC-32, metadata helpers, PC1 DRM & vouchers |
| Reconstruction | `src/structure.rs`, `src/index.rs`, `src/xmlwriter.rs`, `src/opf.rs`, `src/parse_rawml.rs` | Trie, INDX/CNCX/orth/infl parsing, XML writer, NCX/OPF generation, KF7/KF8/dictionary markup reconstruction |
| C ABI boundary | `src/mobi.h`, `src/memory.rs`, `src/mobi.rs` | C header contract, `#[repr(C)]` struct definitions & libc alloc/sync, 126 `extern "C"` exports |
| CLI tools | `tools/common.rs`, `tools/mobitool.rs`, `tools/mobidrm.rs`, `tools/mobimeta.rs` | Rust ports of `libmobi/tools/*.c` |
| Tests | `tests/c_abi.rs`, `tests/markup_md5.rs`, `tests/rawml_md5.rs` | C ABI layout/round-trip and `libmobi` MD5 parity tests |

## Non-Negotiable Engineering Rules

1. **Zero external dependencies**: Never add crates to `[dependencies]` in `Cargo.toml`. Implement required algorithms directly on `std` (or OS system libraries via FFI only where unavoidable, such as libc/`bcrypt.dll`).
2. **Rust Edition 2024 idioms**:
   - Use `unsafe extern "C" { ... }` and `#[unsafe(no_mangle)]`.
   - Wrap unsafe operations inside explicit `unsafe { ... }` blocks inside `unsafe fn` (keep `unsafe_op_in_unsafe_fn` enabled).
   - Prefer let-chains (`if cond && let Some(x) = ...`), `is_none_or`, `strip_prefix`, `size_of_val`, and iterator combinators over range-indexed loops.
3. **No panics on untrusted input**:
   - Never use `.unwrap()` or `.expect()` outside `#[cfg(test)]`.
   - Bounds-check every buffer read, slice index, and offset calculation; return `MobiError` on malformed/truncated data.
4. **Strict `unsafe` isolation**: Keep `unsafe` strictly inside `src/memory.rs`, `src/mobi.rs`, and the Windows `BCryptGenRandom` call in `src/randombytes.rs`. Core parsing/compression/reconstruction stays 100% safe Rust.
5. **Portable tests & clean repo**:
   - Integration tests read `libmobi`'s `tests/` corpus from `LIBMOBI_TESTS_DIR` (falling back to `env!("CARGO_MANIFEST_DIR")/tests`) and skip cleanly when `samples/` or `md5/` is absent.
   - Never commit hardcoded local/home paths, reference clones, compiled C binaries, or temporary test outputs.

## C ABI & Cross-Platform FFI Rules

- **Exported surface (126 symbols)**: Preserve all 123 standard `libmobi` `MOBI_EXPORT` symbols plus the 3 cross-platform FFI buffer extensions:
  - `mobi_load_buffer(m, data, len)`
  - `mobi_write_buffer(m, &out_data, &out_len)`
  - `mobi_free_buffer(ptr)`
  Keep `src/mobi.h` and `src/mobi.rs` / `src/memory.rs` strictly in sync.
- **Exact C struct layouts**: The 14 `#[repr(C)]` structs in `src/memory.rs` must match `src/mobi.h` field-for-field and size-for-size (asserted in `tests/c_abi.rs`).
- **Enum parameters**: Use integer aliases (`MOBI_RET = c_int`, `MOBIExthType = c_int`, `MOBIExthTag = c_uint`, `MOBIFiletype = c_int`, `MOBIEncoding = c_uint`) in `extern "C"` signatures—never Rust `enum`s—so unknown integer tags passed by C callers (e.g. `mobimeta`) cannot cause UB.
- **Allocator safety**: Allocate C-owned return buffers/strings with libc `malloc`/`calloc` (`c_alloc_bytes`, `c_strdup`) so both `libc::free` and `mobi_free_buffer` work safely across Unix and Windows CRTs.
- **Windows `time_t` parity**: Always use `c_time_t` (`i64` on Windows x64, `c_long` elsewhere) for `time_t` parameters (`localtime`, `mobi_drm_addvoucher`).
- **No unwinding across FFI**: Never panic inside `extern "C"` functions; recover poisoned mutexes with `.unwrap_or_else(|e| e.into_inner())`.
- **Hybrid `MOBIData` synchronization**: Always call `sync_mobi_data(m)` after mutating `m->internals`. On hybrid files, `m->next` shares `ph` and `rec` pointers with `m`—never double-free them.

## Byte-for-Byte `libmobi` Parity Quirks

Do not "simplify" these intentional behaviors without re-verifying against `libmobi` MD5 manifests:

- **`reconstruct_links_kf7` (`src/parse_rawml.rs`)**: Link anchors split raw segments first; `orth` insertions track `after_curr` cursor semantics matching `mobi_list_insert` so an `orth` entry at boundary `off > 0` lands before the `<a id="..."></a>` anchor at `off`.
- **`cp1252_to_utf8_exact` (`src/util.rs`)**: Emits replacement bytes `0xff 0xfd` for unmapped bytes (used by `decode_exthstring` and `get_fullname`).
- **`src/xmlwriter.rs`**: Preserves `<?xml version="1.0"?>\n`, 1-space-per-level indentation, and `xmlns` flushed on tag close.
- **`tools/mobitool.rs`**: `-s` writes `resource{:05}.opf` / `resource{:05}.ncx` (matching `test.sh` MD5 checks); `-e` uses `OEBPS/content.opf`.
- **`tools/mobidrm.rs`**: Refuses rented documents (`EXTH_RENTAL != 0`) with the exact message `"Can't remove DRM from rented documents"`.
- **`mobi_add_exthrecord` (`src/mobi.rs`)**: Converts host-endian `u32` to big-endian when `tag` is `EXTH_NUMERIC` and `size == 4`.

## Verification Gate

Run before finishing any change:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```

When touching C ABI, headers, structs, or core parsing/DRM logic, also run the specialized skills:

- [verify-c-abi](.agents/skills/verify-c-abi/SKILL.md) — validate `src/mobi.h`, `libmobi.so` symbol diff (126/126), `tests/c_abi.rs`, and optional original C tool linking.
- [verify-libmobi-parity](.agents/skills/verify-libmobi-parity/SKILL.md) — validate MD5 parity and CLI round-trips via `LIBMOBI_TESTS_DIR`.
