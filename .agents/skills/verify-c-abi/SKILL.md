---
name: verify-c-abi
description: >-
  Verifies oxymobi's C header syntax, shared library exported symbol parity
  against src/mobi.h, #[repr(C)] struct sizes, and optional linking with
  original libmobi C tools. Use after modifying src/mobi.h, src/mobi.rs,
  src/memory.rs, or any extern "C" signature.
---

# Verify C ABI

Run from the repository root. Put any temporary files under `/tmp`, never inside the repository.

## 1. Check `src/mobi.h` Syntax

```sh
gcc -fsyntax-only -x c src/mobi.h
```

Must exit 0 with no errors.

## 2. Build Release Library & Check Exact Symbol Parity

```sh
cargo build --release
grep -oE 'MOBI_EXPORT .* mobi_[a-zA-Z0-9_]+\(' src/mobi.h \
  | sed -E 's/.* (mobi_[a-zA-Z0-9_]+)\(/\1/' \
  | sort -u > /tmp/oxymobi_expected_syms.txt
nm -D --defined-only target/release/libmobi.so \
  | awk '$3 ~ /^mobi_/ {print $3}' \
  | sort -u > /tmp/oxymobi_actual_syms.txt
diff -u /tmp/oxymobi_expected_syms.txt /tmp/oxymobi_actual_syms.txt
wc -l /tmp/oxymobi_actual_syms.txt
rm -f /tmp/oxymobi_expected_syms.txt /tmp/oxymobi_actual_syms.txt
```

Expect an empty `diff` and **126** exported symbols (123 standard `libmobi` exports + `mobi_load_buffer`, `mobi_write_buffer`, `mobi_free_buffer`).

## 3. Run C ABI Integration Tests

```sh
cargo test --release --test c_abi
```

If a `libmobi` corpus is available, run with `LIBMOBI_TESTS_DIR=/path/to/libmobi/tests` to also exercise file/buffer/DRM round-trips.

## 4. Optional: Compile & Smoke-Test Original `libmobi` C Tools

When a checkout of `bfabiszewski/libmobi` is available at `$LIBMOBI_DIR`:

```sh
REPO="$(pwd)"
OUT="/tmp/oxymobi_c_abi_test"
rm -rf "$OUT" && mkdir -p "$OUT"
gcc -O2 -DUSE_ENCRYPTION -I"$REPO/src" -I"$LIBMOBI_DIR/tools" \
  "$LIBMOBI_DIR/tools/mobitool.c" "$LIBMOBI_DIR/tools/common.c" \
  -L"$REPO/target/release" -Wl,-rpath,"$REPO/target/release" -lmobi \
  -o "$OUT/c_mobitool"
gcc -O2 -DUSE_ENCRYPTION -I"$REPO/src" -I"$LIBMOBI_DIR/tools" \
  "$LIBMOBI_DIR/tools/mobidrm.c" "$LIBMOBI_DIR/tools/common.c" \
  -L"$REPO/target/release" -Wl,-rpath,"$REPO/target/release" -lmobi \
  -o "$OUT/c_mobidrm"
gcc -O2 -DUSE_ENCRYPTION -I"$REPO/src" -I"$LIBMOBI_DIR/tools" \
  "$LIBMOBI_DIR/tools/mobimeta.c" "$LIBMOBI_DIR/tools/common.c" \
  -L"$REPO/target/release" -Wl,-rpath,"$REPO/target/release" -lmobi \
  -o "$OUT/c_mobimeta"
"$OUT/c_mobitool" -v
rm -rf "$OUT"
```

Note: `mobitool.c` is compiled without `-DUSE_XMLWRITER` because `miniz.c` is internal to `mobitool.c` and not part of `libmobi`'s public ABI.
