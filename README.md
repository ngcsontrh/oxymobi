# oxymobi (`libmobi` in pure Rust)

A pure-Rust, zero-dependency port of [libmobi](https://github.com/bfabiszewski/libmobi) matching its **file structure**, **C header (`src/mobi.h`)**, and **full C ABI/API** (123 standard `MOBI_EXPORT` symbols plus 3 cross-platform FFI buffer extensions = 126 exports in `libmobi.so` and `libmobi.a`), plus Rust-native APIs and CLI tools.

## Project Structure

Mirrors `bfabiszewski/libmobi`:

- `src/mobi.h` — C header from `libmobi` plus the 3 FFI buffer extension declarations
- `src/mobi.rs` — all `#[unsafe(no_mangle)] extern "C" fn mobi_*` exports matching `src/mobi.h`
- `src/memory.rs` — `#[repr(C)]` struct definitions, libc allocation/sync, `mobi_init` / `mobi_free` / `mobi_init_rawml` / `mobi_free_rawml`
- `src/{buffer,compression,debug,encryption,index,meta,miniz,opf,parse_rawml,randombytes,read,sha1,structure,util,write,xmlwriter}.rs` — core library modules (plus `src/{error,types,lib}.rs`)
- `tools/{common,mobitool,mobidrm,mobimeta}.rs` — CLI utilities
- `tests/{c_abi,markup_md5,rawml_md5}.rs` — C ABI layout/round-trip and MD5 parity tests

## Building

```sh
cargo build --release
```

Outputs in `target/release/`:

- `libmobi.so` — drop-in shared C library exporting all 126 `mobi_*` symbols from `src/mobi.h`
- `libmobi.a` — static C library
- `libmobi.rlib` — Rust library crate (`use mobi::...`)
- `mobitool`, `mobidrm`, `mobimeta` — pure-Rust CLI tools

## Using from C (drop-in `libmobi` ABI/API)

```sh
gcc -O2 -Isrc your_app.c -Ltarget/release -Wl,-rpath,target/release -lmobi -o your_app
```

All 123 standard `MOBI_EXPORT` functions and structs declared in `src/mobi.h` are binary-compatible with C callers—including `libmobi`'s own unmodified `tools/{mobitool,mobidrm,mobimeta}.c`.

For C#, Python, Go, and other FFI callers that work with in-memory byte arrays and should avoid calling `libc::free` or passing `FILE *`, three extension functions are also exported:

- `mobi_load_buffer(m, data, len)` — load a MOBI document directly from memory
- `mobi_write_buffer(m, &out_data, &out_len)` — serialize a MOBI document into a library-allocated byte buffer
- `mobi_free_buffer(ptr)` — free any buffer or string returned by the library using its own allocator

## Using from Rust

```rust
use mobi::{load_filename, parse_rawml, write_filename};

fn main() -> mobi::Result<()> {
    let mut book = load_filename("book.mobi")?;
    println!("Title: {:?}", book.meta_get_title());
    println!("Author: {:?}", book.meta_get_author());
    println!("Version: {}", book.get_fileversion());

    let rawml_bytes = book.get_rawml()?;
    println!("RAWML size: {} bytes", rawml_bytes.len());

    let rawml = parse_rawml(&book)?;
    println!(
        "Parts: {} markup, {} flows, {} resources",
        rawml.markup.len(),
        rawml.flow.len(),
        rawml.resources.len()
    );

    book.meta_set_title("Updated Title")?;
    write_filename("book-updated.mobi", &mut book)?;
    Ok(())
}
```

## CLI Tools

- **`mobitool`** — inspect headers/metadata, dump rawml (`-d`), reconstruct source markup (`-s`), package EPUB (`-e`, stored ZIP), dump cover (`-c`), dump raw records (`-r`), extract embedded source/log (`-x`), parse KF7 part of hybrid files (`-7`), split hybrid files (`-t`), decrypt with `-p <pid>` / `-P <serial>`.
- **`mobidrm`** — decrypt (`-d`) or encrypt (`-e`) documents with PID (`-p`), device serial (`-s`), and optional validity dates (`-f yyyy-mm-dd`, `-t yyyy-mm-dd`). Handles hybrid KF7/KF8 dual encryption (`.mobi` + `.azw3`), default watermark/tamperkeys, and refuses rented documents.
- **`mobimeta`** — inspect or edit named metadata keys (`-a ?` lists valid keys) and numeric EXTH tags with `-a`, `-s`, and `-d`.

## Testing

```sh
cargo test --release
```

The MD5 parity and sample-based C ABI tests look for `libmobi`'s `tests/` directory (`samples/` and `md5/`) via `LIBMOBI_TESTS_DIR` and skip cleanly when absent:

```sh
LIBMOBI_TESTS_DIR=/path/to/libmobi/tests cargo test --release
```

## License & Attribution

Licensed under **LGPL-3.0-or-later**.

- Ported from [bfabiszewski/libmobi](https://github.com/bfabiszewski/libmobi) by Bartek Fabiszewski.
- PC1 (Pukall Cipher 1) DRM algorithm attributed to Alexander Pukall.
