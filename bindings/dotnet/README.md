# OxyMobi .NET Bindings

.NET (`net8.0`, `net10.0` LTS; NativeAOT-compatible) bindings for `oxymobi`, generated from [`src/mobi.h`](../../src/mobi.h) with `ClangSharpPInvokeGenerator` and upgraded to source-generated `[LibraryImport]`.

## Layout

- `generate.rsp` — `ClangSharpPInvokeGenerator` configuration (`codegen=default`, `file=multi`, `disable-runtime-marshalling`, `file-scoped-namespaces`, excludes `FILE*` / `struct tm` functions).
- `generate.sh` — Runs ClangSharp and upgrades generated `[DllImport]` declarations to `[LibraryImport("mobi")]` + `[UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]` with explicit `UnmanagedType.U1` marshalling for `bool`.
- `OxyMobi.Native/` — Low-level generated interop bindings (`[assembly: DisableRuntimeMarshalling]`, `IsAotCompatible=true`).
- `OxyMobi/` — Safe managed `IDisposable` wrapper (`MobiDocument`, `MobiException`) using `mobi_load_buffer`, `mobi_write_buffer`, and `mobi_free_buffer`.
- `OxyMobi.Tests/` — xUnit tests covering library loading, struct layout sizes, disposal safety, and metadata/buffer round-trips.

## Build & Test

```sh
# 1. Build the native Rust cdylib
cargo build --release --lib

# 2. (Optional) Regenerate bindings from src/mobi.h
./bindings/dotnet/generate.sh

# 3. Run .NET tests
LD_LIBRARY_PATH="$PWD/target/release" dotnet test bindings/dotnet/OxyMobi.slnx
```

## Usage

```csharp
using OxyMobi;

using var doc = MobiDocument.LoadFile("book.mobi");
Console.WriteLine($"Title: {doc.Title}, Author: {doc.Author}");
Console.WriteLine($"KF8: {doc.IsKf8}, Hybrid: {doc.IsHybrid}, Version: {doc.FileVersion}");

byte[] rawml = doc.GetRawml();
doc.Title = "Updated Title";
File.WriteAllBytes("book-updated.mobi", doc.Write());
```

For full API details (metadata properties, DRM, error codes, low-level `OxyMobi.Native.NativeMethods`), see [docs/API.md](../../docs/API.md#3-net--c-api-bindingsdotnet).

## NuGet Packaging

For the cross-platform `runtimes/<rid>/native/` layout, `.csproj` metadata checklist, and `dotnet pack` / `dotnet nuget push` commands, see [docs/PUBLISHING.md](../../docs/PUBLISHING.md#3-publishing-to-nuget-oxymobi--oxymobinative).
