# API Reference & Usage Guide

`oxymobi` exposes four interfaces over the same pure-Rust core:

1. **Rust API** — Cargo package `oxymobi`, library target `mobi` (`use mobi::...`)
2. **C ABI** — Drop-in `libmobi` replacement (`src/mobi.h`, 126 exported `mobi_*` symbols)
3. **.NET / C# API** — Safe `IDisposable` wrapper (`OxyMobi`) and low-level `LibraryImport` bindings (`OxyMobi.Native`)
4. **CLI Tools** — `mobitool`, `mobidrm`, and `mobimeta`

---

## 1. Rust API (`oxymobi` / `use mobi::...`)

> **Important naming note:** The package name on Cargo / crates.io is `oxymobi`, while `[lib] name = "mobi"` in [`Cargo.toml`](../Cargo.toml). Add `oxymobi` as a dependency and import symbols from `mobi`.

```toml
[dependencies]
oxymobi = "0.1"
```

### Loading & Writing

| Function | Description |
| --- | --- |
| `mobi::load_filename(path)` | Load a MOBI/AZW/AZW3/PRC document from disk |
| `mobi::load_bytes(bytes)` | Load directly from a `&[u8]` slice |
| `mobi::load_bytes_with_opt(bytes, use_kf8)` | Load from memory, choosing whether to parse the KF8 part first on hybrid files |
| `mobi::load_reader(&mut reader)` | Load from any `std::io::Read` |
| `mobi::write_filename(path, &mut book)` | Write modified document to disk |
| `mobi::write_to_vec(&mut book)` | Serialize modified document into a `Vec<u8>` |
| `mobi::write_file(&mut writer, &mut book)` | Serialize into any `std::io::Write` |
| `mobi::version()` | Return crate version string |

### Inspecting `MobiData`

- **Format & flags:** `is_kf8()`, `is_hybrid()`, `is_mobipocket()`, `is_textread()`, `is_dictionary()`, `is_replica()`, `is_encrypted()`, `has_drmkey()`, `has_drmcookies()`
- **Headers & records:** `get_fileversion()`, `get_encoding()`, `is_cp1252()`, `get_records_count()`, `get_record_by_seqnumber(i)`, `get_record_by_uid(uid)`, `get_textrecord_maxsize()`, `get_text_maxsize()`, `get_first_resource_record()`, `get_kf8offset()`, `get_kf8boundary_seqnumber()`
- **Hybrid switching:** `parse_kf7()`, `parse_kf8()`, `swap_mobidata()`, `remove_hybrid_part(remove_kf8)`
- **Full name & PDB name:** `get_fullname(max_len)`, `set_fullname(name)`, `set_pdbname(name)`
- **Embedded extras:** `get_embedded_source()`, `get_embedded_log()`

### Metadata Helpers & Raw EXTH Records

Each named metadata field on `MobiData` supports `meta_get_<field>()`, `meta_add_<field>(val)`, `meta_set_<field>(val)`, and `meta_delete_<field>()`:

- `title`, `author`, `subject`, `publisher`, `publishdate`, `description`, `imprint`, `contributor`, `review`, `copyright`, `isbn`, `asin`, `language`

For arbitrary EXTH tags:

- `get_exthrecord_by_tag(ExthTag)` / `get_exthrecord_by_tag_u32(u32)`
- `add_exthrecord(ExthTag, &[u8])` / `add_exthrecord_raw(u32, &[u8])` / `add_exthrecord_u32(ExthTag, u32)`
- `delete_exthrecord_by_tag(ExthTag)` / `delete_exthrecord_by_tag_u32(u32)`
- `decode_exthstring(&[u8])`

### Parsing & Reconstruction (`RAWML`)

- `book.get_rawml()` — Decompresses and returns raw markup bytes (`Vec<u8>`).
- `mobi::parse_rawml(&book)` — Full parse with TOC, dictionary indices, and link/source reconstruction enabled.
- `mobi::parse_rawml_opt(&book, parse_toc, parse_dict, reconstruct)` — Fine-grained control matching `mobi_parse_rawml_opt`.

On the returned `MobiRawml`:

- `rawml.markup`, `rawml.flow`, `rawml.resources` — Reconstructed markup parts, CSS/JS/SVG flows, and media/font resources.
- `rawml.is_kf8()`
- `rawml.get_flow_by_uid(uid)` / `rawml.get_flow_by_fid(fid)`
- `rawml.get_resource_by_uid(uid)` / `rawml.get_resource_by_fid(fid)`
- `rawml.get_part_by_uid(uid)` / `rawml.get_resourcetype_by_uid(uid)`

### DRM Operations

```rust
use mobi::{load_filename, write_filename, ExthTag};

fn main() -> mobi::Result<()> {
    let mut book = load_filename("protected.azw3")?;

    // Decrypt using a PID or device serial number
    book.drm_setkey(Some("YOUR_PID"))?;
    // Or: book.drm_setkey_serial("DEVICE_SERIAL")?;
    book.drm_decrypt()?;
    write_filename("decrypted.azw3", &mut book)?;

    // Encrypt with a voucher (timestamps are Unix seconds)
    book.drm_addvoucher(Some("DEVICE_SERIAL"), 0, 0, &[ExthTag::Title])?;
    book.drm_encrypt()?;
    write_filename("reencrypted.azw3", &mut book)?;
    Ok(())
}
```

Use `book.drm_delkey()` to clear the active key.

### Error Handling (`MobiError`)

All fallible Rust functions return `mobi::Result<T>` (`Result<T, MobiError>`). Calling `err.code()` maps each variant to `libmobi`'s numeric `MOBI_RET` code:

| Code | `MOBI_RET` | `MobiError` Variant |
| ---: | --- | --- |
| 0 | `MOBI_SUCCESS` | *(Ok)* |
| 1 | `MOBI_ERROR` | `Error(String)` / `Io(io::Error)` |
| 2 | `MOBI_PARAM_ERR` | `ParamErr` |
| 3 | `MOBI_DATA_CORRUPT` | `DataCorrupt(String)` |
| 4 | `MOBI_FILE_NOT_FOUND` | `FileNotFound` |
| 5 | `MOBI_FILE_ENCRYPTED` | `FileEncrypted` |
| 6 | `MOBI_FILE_UNSUPPORTED` | `FileUnsupported` |
| 7 | `MOBI_MALLOC_FAILED` | `MallocFailed` |
| 8 | `MOBI_INIT_FAILED` | `InitFailed` |
| 9 | `MOBI_BUFFER_END` | `BufferEnd` |
| 10 | `MOBI_XML_ERR` | `XmlErr(String)` |
| 11 | `MOBI_DRM_PIDINV` | `DrmPidInvalid` |
| 12 | `MOBI_DRM_KEYNOTFOUND` | `DrmKeyNotFound` |
| 13 | `MOBI_DRM_UNSUPPORTED` | `DrmUnsupported` |
| 14 | `MOBI_WRITE_FAILED` | `WriteFailed` |
| 15 | `MOBI_DRM_EXPIRED` | `DrmExpired` |
| 16 | `MOBI_DRM_RANDOM_ERR` | `DrmRandomErr` |

---

## 2. C ABI (`src/mobi.h`)

`oxymobi` builds `libmobi.so` / `libmobi.dylib` / `mobi.dll` and `libmobi.a` exporting **126 symbols**:

- All **123** standard `MOBI_EXPORT` symbols from `bfabiszewski/libmobi`
- **3** cross-platform FFI buffer extensions (no `FILE *` or cross-CRT `free()` required):
  - `MOBI_RET mobi_load_buffer(MOBIData *m, const unsigned char *data, size_t len);`
  - `MOBI_RET mobi_write_buffer(MOBIData *m, unsigned char **out_data, size_t *out_len);`
  - `void mobi_free_buffer(void *ptr);`

### Compiling Against `libmobi`

```sh
cargo build --release --lib
gcc -O2 -Isrc app.c -Ltarget/release -Wl,-rpath,target/release -lmobi -o app
```

### Minimal C Example

```c
#include <stdio.h>
#include "mobi.h"

int main(int argc, char **argv) {
    if (argc < 2) return 1;

    MOBIData *m = mobi_init();
    if (!m) return 1;

    MOBI_RET ret = mobi_load_filename(m, argv[1]);
    if (ret != MOBI_SUCCESS) {
        fprintf(stderr, "load failed: %d\n", ret);
        mobi_free(m);
        return 1;
    }

    char *title = mobi_meta_get_title(m);
    if (title) {
        printf("Title: %s\n", title);
        mobi_free_buffer(title);
    }

    mobi_free(m);
    return 0;
}
```

### FFI Ownership & Safety Rules

- Always pair `mobi_init()` with `mobi_free()` on the **root** handle (hybrid files share pointers between `m` and `m->next`).
- Always free library-returned strings and buffers with `mobi_free_buffer(ptr)` (or `free(ptr)` on the same CRT).
- On Windows, keep native `mobi.dll` next to your executable or on `PATH`.

---

## 3. .NET / C# API (`bindings/dotnet`)

The .NET solution (`bindings/dotnet/OxyMobi.slnx`) targets `net8.0` and `net10.0` with NativeAOT compatibility enabled (`IsAotCompatible=true`):

- **`OxyMobi`** — Safe managed wrapper (`MobiDocument`, `MobiException`, `MobiErrorCode`)
- **`OxyMobi.Native`** — Source-generated `[LibraryImport("mobi")]` bindings and `#[repr(C)]`-matched structs

### High-Level Usage (`MobiDocument`)

```csharp
using OxyMobi;

Console.WriteLine($"oxymobi {MobiDocument.LibraryVersion}");

using var doc = MobiDocument.LoadFile("book.mobi");
Console.WriteLine($"Title: {doc.Title}");
Console.WriteLine($"Author: {doc.Author}");
Console.WriteLine($"KF8: {doc.IsKf8}, Hybrid: {doc.IsHybrid}, Version: {doc.FileVersion}");

// Read raw decompressed markup bytes
byte[] rawml = doc.GetRawml();

// Edit metadata and serialize to bytes
doc.Title = "Updated Title";
byte[] updated = doc.Write();
File.WriteAllBytes("book-updated.mobi", updated);
```

### `MobiDocument` Members

- **Factories:** `Create()`, `Load(ReadOnlySpan<byte>)`, `LoadFile(string)`
- **Output:** `Write() -> byte[]`, `GetRawml() -> byte[]`
- **Parsing:** `ParseKf7()`, `ParseKf8()`
- **Flags & info:** `LibraryVersion`, `IsEncrypted`, `IsHybrid`, `IsKf8`, `IsMobipocket`, `IsDictionary`, `IsReplica`, `FileVersion`, `GetFullName()`
- **Metadata properties (get/set; setting `null` deletes):** `Title`, `Author`, `Publisher`, `Description`, `Isbn`, `Language`, `Asin`
- **DRM:** `SetDrmKey(string pid)`, `Decrypt()`, `Encrypt()`
- **Errors:** Native failures throw `MobiException` with `ErrorCode` (`MobiErrorCode` matching `MOBI_RET` 0–16).

### Low-Level Usage (`OxyMobi.Native`)

If you need any of the 126 C API functions not yet wrapped on `MobiDocument`, call `OxyMobi.Native.NativeMethods.*` directly inside an `unsafe` block. Note that `FILE *` and `struct tm` functions are excluded by `bindings/dotnet/generate.rsp` in favor of `mobi_load_buffer` / `mobi_write_buffer`.

---

## 4. CLI Tools

Build with `cargo build --release` (binaries are placed in `target/release/`):

| Tool | Purpose & Common Flags |
| --- | --- |
| `mobitool` | Inspect metadata/headers, dump rawml (`-d`), reconstruct source (`-s`), package EPUB (`-e`), dump cover (`-c`), dump raw records (`-r`), extract embedded source/log (`-x`), parse KF7 part (`-7`), split hybrid files (`-t`), decrypt with `-p <pid>` / `-P <serial>` |
| `mobidrm` | Decrypt (`-d`) or encrypt (`-e`) with PID (`-p`), serial (`-s`), validity dates (`-f yyyy-mm-dd`, `-t yyyy-mm-dd`). Handles hybrid dual encryption; refuses rented documents (`EXTH_RENTAL != 0`) |
| `mobimeta` | Inspect or edit metadata keys (`-a ?` lists valid keys) and numeric EXTH tags with `-a`, `-s`, and `-d` |
