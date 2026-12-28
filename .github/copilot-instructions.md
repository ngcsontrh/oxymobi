# GitHub Copilot Instructions — oxymobi

See [AGENTS.md](../AGENTS.md) for the full architecture, module map, and `libmobi` parity quirks.

## Key Constraints

- **Zero external dependencies**: Keep `[dependencies]` empty in `Cargo.toml` (`std` + minimal OS/libc FFI only). License is `LGPL-3.0-or-later` (`COPYING`).
- **Rust Edition 2024**: Use `unsafe extern "C"`, `#[unsafe(no_mangle)]`, explicit `unsafe { ... }` blocks inside `unsafe fn`, let-chains, `is_none_or`, and `strip_prefix`.
- **No panics on untrusted input**: No `.unwrap()` or `.expect()` outside `#[cfg(test)]`; bounds-check all reads and return `MobiError`.
- **Isolate `unsafe`**: Keep `unsafe` strictly inside `src/memory.rs`, `src/mobi.rs`, and the Windows `BCryptGenRandom` call in `src/randombytes.rs`.
- **C ABI stability**: Keep all **126** exported `mobi_*` symbols (123 standard `libmobi` + `mobi_load_buffer`, `mobi_write_buffer`, `mobi_free_buffer`) and all 14 `#[repr(C)]` structs synced with `src/mobi.h`.
  - Use integer aliases (not Rust `enum`s) in `extern "C"` signatures for arbitrary C enum values.
  - Use `c_time_t` (`i64` on Win64, `c_long` elsewhere) for `time_t`.
  - Allocate C-owned return buffers via libc `malloc`/`calloc`; never panic across FFI; call `sync_mobi_data(m)` after mutating `m->internals`; never double-free shared `ph`/`rec` pointers on hybrid `m->next`.
- **Portable tests**: Read corpus via `LIBMOBI_TESTS_DIR` (fallback `CARGO_MANIFEST_DIR/tests`) and skip cleanly if missing. Never commit hardcoded local paths or temp files.
- **Preserve `libmobi` parity quirks**: Do not alter `reconstruct_links_kf7` cursor semantics, `cp1252_to_utf8_exact`, `xmlwriter.rs` formatting, `mobitool -s` OPF/NCX naming, `mobidrm` rented-doc refusal message, or host-endian `EXTH_NUMERIC` handling in `mobi_add_exthrecord`.

## Verification Commands

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```

For C ABI and corpus parity checks, follow `.agents/skills/verify-c-abi/SKILL.md` and `.agents/skills/verify-libmobi-parity/SKILL.md`.
