---
name: verify-libmobi-parity
description: >-
  Verifies byte-for-byte MD5 parity and CLI round-trips for oxymobi against a
  libmobi test corpus (samples/ and md5/). Use after modifying parsing,
  compression, DRM, indexing, OPF/NCX generation, XML output, or CLI tools.
---

# Verify `libmobi` Parity

Run from the repository root. Never copy sample files or temporary outputs into the repository; write scratch outputs under `/tmp`.

## 1. Run Rust Integration Tests Against the Corpus

Set `LIBMOBI_TESTS_DIR` to the `tests/` directory of a `bfabiszewski/libmobi` checkout (containing `samples/` and `md5/`):

```sh
LIBMOBI_TESTS_DIR=/path/to/libmobi/tests cargo test --release
```

Expect all tests to pass (`unit`, `c_abi`, `markup_md5`, `rawml_md5`). Also confirm standalone portability without the corpus:

```sh
cargo test --release
```

Corpus-dependent checks should skip cleanly and exit 0.

## 2. Verify CLI Tools (`mobitool`, `mobidrm`, `mobimeta`)

```sh
cargo build --release
LIBMOBI_TESTS_DIR=/path/to/libmobi/tests
SAMPLES="$LIBMOBI_TESTS_DIR/samples"
MD5DIR="$LIBMOBI_TESTS_DIR/md5"
TMP="/tmp/oxymobi_parity_tmp"
rm -rf "$TMP" && mkdir -p "$TMP"

for testfile in "$SAMPLES"/*.mobi; do
  basefile="$(basename "$testfile")"
  stem="${basefile%.*}"
  opts=()
  if [[ "$basefile" == sample-drm_pid* ]]; then
    pid="${basefile:14:10}"
    opts=(-p "${pid//^/*}")
  fi

  md5="$(md5sum "$testfile" | awk '{print $1}')"
  ./target/release/mobitool -o "$TMP" -s "${opts[@]}" "$testfile" >/dev/null
  (cd "$TMP/${stem}_markup" && md5sum * > "$TMP/actual_markup.md5")
  diff -w "$TMP/actual_markup.md5" "$MD5DIR/${md5}_markup.md5"

  ./target/release/mobitool -o "$TMP" -d "${opts[@]}" "$testfile" >/dev/null
  exp="$(awk '{print $1}' "$MD5DIR/${md5}_rawml.md5")"
  act="$(md5sum "$TMP/${stem}.rawml" | awk '{print $1}')"
  [[ "$exp" == "$act" ]]
  rm -rf "$TMP/${stem}_markup" "$TMP/${stem}.rawml" "$TMP/actual_markup.md5"
done

# Expected error (no panic) on invalid sample
if [[ -f "$SAMPLES/sample-invalid-indx.fail" ]]; then
  ! ./target/release/mobitool -o "$TMP" -s "$SAMPLES/sample-invalid-indx.fail" > "$TMP/fail.log" 2>&1
  ! grep -qi "panic" "$TMP/fail.log"
fi

rm -rf "$TMP"
```

## 3. Additional Smoke Checks

- DRM decrypt/encrypt round-trips: `./target/release/mobidrm -e -s B001XXXXXXXXXXXX -o "$TMP" <file.mobi>` and `-d -p <pid> -o "$TMP" <drm.mobi>` (rented docs must exit non-zero printing `"Can't remove DRM from rented documents"`).
- Metadata round-trip: `./target/release/mobimeta -a "subject=Test,999=Custom" -s "title=New" <in.mobi> <out.mobi>` followed by `-d "subject,999"`.
- Hybrid files: `./target/release/mobitool -7 -s <hybrid.mobi>` and `-t <hybrid.mobi>`.
- EPUB packaging: `./target/release/mobitool -e -o "$TMP" <file.mobi>` (verify `mimetype` is the first ZIP entry and archive passes `zipfile.testzip()`).
