# Publishing Guide (crates.io & NuGet)

Checklist and exact commands for releasing `oxymobi` to **crates.io** and the .NET bindings (`OxyMobi` / `OxyMobi.Native`) to **NuGet**.

---

## 1. Pre-Release Verification

Run this gate before tagging or publishing any release:

```sh
# Rust formatting, lints, docs, and tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo doc --no-deps
cargo test --release

# Optional: libmobi MD5 parity tests (if you have a libmobi tests/ corpus)
LIBMOBI_TESTS_DIR=/path/to/libmobi/tests cargo test --release

# .NET bindings build & tests
cargo build --release --lib
LD_LIBRARY_PATH="$PWD/target/release" dotnet test bindings/dotnet/OxyMobi.slnx
```

---

## 2. Publishing to crates.io (`oxymobi`)

### Current Status

[`Cargo.toml`](../Cargo.toml) already includes the core crates.io metadata:

- `name = "oxymobi"`, `version = "0.1.0"`, `edition = "2024"`
- `license = "LGPL-3.0-or-later"`
- `description`, `readme = "README.md"`, `repository`, `keywords`, `categories`
- `exclude = [".agents/", ".github/", "AGENTS.md", "CLAUDE.md"]`
- `[lib] name = "mobi"` (`rlib`, `staticlib`, `cdylib`)
- Zero external `[dependencies]`

### Recommended Check Before First Publish

1. **Bump `version`** in `Cargo.toml` (and keep `Cargo.lock` updated).
2. **Exclude large/non-Rust directories** if you don't want `bindings/` or `docs/` bundled into the crate tarball—or leave `docs/` in if you want offline docs.
3. **Inspect packaged files** to make sure `COPYING`, `README.md`, `src/mobi.h`, `src/**/*.rs`, and `tools/**/*.rs` are included and no temporary/test outputs leak in:
   ```sh
   cargo package --list
   ```
4. **Dry-run publish** (verifies compilation inside an isolated extracted tarball):
   ```sh
   cargo publish --dry-run
   ```
5. **Log in and publish**:
   ```sh
   cargo login
   cargo publish
   ```

> **Note for Rust users & docs.rs:** Users install `oxymobi = "0.1"` in `Cargo.toml` and import `use mobi::...;` because `[lib] name = "mobi"`.

---

## 3. Publishing to NuGet (`OxyMobi` & `OxyMobi.Native`)

### Current Status

Both `OxyMobi.Native.csproj` and `OxyMobi.csproj` are already configured with NuGet metadata (`PackageId`, `Version`, `Authors`, `Description`, `PackageLicenseExpression`, `PackageProjectUrl`, `RepositoryUrl`, `PackageTags`, `PackageReadmeFile`, `GenerateDocumentationFile`), and `OxyMobi.Native.csproj` already packs `runtimes/**/*` into the `.nupkg`. Only the pre-built native binaries per RID need to be placed in `bindings/dotnet/OxyMobi.Native/runtimes/<rid>/native/` before packing.

### Step 1: Build Native Binaries per Runtime Identifier (RID)

`OxyMobi.Native` loads the native library named `"mobi"` via `[LibraryImport("mobi")]`. Build the cdylib for each target RID you want to ship and place it under `bindings/dotnet/OxyMobi.Native/runtimes/<rid>/native/`:

| RID | Cargo Target | Output Artifact | Target Path inside `.nupkg` |
| --- | --- | --- | --- |
| `linux-x64` | `x86_64-unknown-linux-gnu` | `libmobi.so` | `runtimes/linux-x64/native/libmobi.so` |
| `linux-arm64` | `aarch64-unknown-linux-gnu` | `libmobi.so` | `runtimes/linux-arm64/native/libmobi.so` |
| `osx-arm64` | `aarch64-apple-darwin` | `libmobi.dylib` | `runtimes/osx-arm64/native/libmobi.dylib` |
| `osx-x64` | `x86_64-apple-darwin` | `libmobi.dylib` | `runtimes/osx-x64/native/libmobi.dylib` |
| `win-x64` | `x86_64-pc-windows-msvc` | `mobi.dll` | `runtimes/win-x64/native/mobi.dll` |

Example build for the current host:

```sh
cargo build --release --lib --target x86_64-unknown-linux-gnu
```

### Step 2: Keep Metadata & Versions Aligned

Both `.csproj` files already include the required NuGet metadata and `runtimes/` packing rule. When bumping a release, update `<Version>` in both `OxyMobi.Native.csproj` and `OxyMobi.csproj` to match `Cargo.toml` so the managed wrapper and native `src/mobi.h` ABI never drift. If you change `src/mobi.h`, regenerate bindings first with `./bindings/dotnet/generate.sh`.

### Step 3: Pack & Push

```sh
dotnet pack bindings/dotnet/OxyMobi.Native/OxyMobi.Native.csproj -c Release -o artifacts/nuget
dotnet pack bindings/dotnet/OxyMobi/OxyMobi.csproj -c Release -o artifacts/nuget

# Inspect generated .nupkg contents before pushing
unzip -l artifacts/nuget/OxyMobi.Native.0.1.0.nupkg
unzip -l artifacts/nuget/OxyMobi.0.1.0.nupkg

# Push to NuGet.org (push Native first, or both together)
dotnet nuget push artifacts/nuget/OxyMobi.Native.0.1.0.nupkg --api-key "$NUGET_API_KEY" --source https://api.nuget.org/v3/index.json
dotnet nuget push artifacts/nuget/OxyMobi.0.1.0.nupkg --api-key "$NUGET_API_KEY" --source https://api.nuget.org/v3/index.json
```

*(On `net8.0+`, you can verify consuming the package with a local feed via `dotnet nuget add source ./artifacts/nuget --name local-oxymobi` before pushing publicly.)*

---

## 4. Tagging & Version Alignment

Keep versions synchronized across:

1. `Cargo.toml` (`version`)
2. `bindings/dotnet/OxyMobi.Native/OxyMobi.Native.csproj` (`Version`)
3. `bindings/dotnet/OxyMobi/OxyMobi.csproj` (`Version`)
4. Git tag (e.g. `v0.1.0`)

Note: Remember to preserve **LGPL-3.0-or-later** attribution (`COPYING`) in every published package, referencing `bfabiszewski/libmobi` and Alexander Pukall (PC1).
