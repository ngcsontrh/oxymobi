use std::fs;
use std::path::Path;
use std::process::Command;

use mobi::{load_filename, write_to_vec};

fn libmobi_tests_dir() -> std::path::PathBuf {
    std::env::var_os("LIBMOBI_TESTS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"))
}

fn md5_of_file(path: &Path) -> String {
    let out = Command::new("md5sum")
        .arg(path)
        .output()
        .expect("md5sum command");
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    s.split_whitespace().next().unwrap().to_string()
}

fn md5_of_bytes(bytes: &[u8]) -> String {
    let tmp = std::env::temp_dir().join(format!(
        "oxymobi_md5_{}_{}",
        std::process::id(),
        bytes.len()
    ));
    fs::write(&tmp, bytes).unwrap();
    let hash = md5_of_file(&tmp);
    let _ = fs::remove_file(&tmp);
    hash
}

#[test]
fn verify_all_rawml_md5_and_drm_roundtrip() {
    let base_dir = libmobi_tests_dir();
    let samples_dir = base_dir.join("samples");
    let md5_dir = base_dir.join("md5");
    if !samples_dir.is_dir() || !md5_dir.is_dir() {
        eprintln!(
            "Skipping rawml_md5 test: corpus directory not found at {} (set LIBMOBI_TESTS_DIR)",
            base_dir.display()
        );
        return;
    }
    let mut tested = 0;

    for entry in fs::read_dir(&samples_dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".mobi") {
            continue;
        }
        let sample_md5 = md5_of_file(&path);
        let expected_path = md5_dir.join(format!("{sample_md5}_rawml.md5"));
        let expected = fs::read_to_string(&expected_path)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();

        let mut m = load_filename(&path).unwrap_or_else(|e| panic!("Failed loading {name}: {e}"));
        if name.starts_with("sample-drm_pid") {
            let pid = &name[14..24].replace('^', "*");
            m.drm_setkey(Some(pid))
                .unwrap_or_else(|e| panic!("Failed setting PID {pid} for {name}: {e}"));
        }
        let rawml = m
            .get_rawml()
            .unwrap_or_else(|e| panic!("Failed get_rawml for {name}: {e}"));
        let actual = md5_of_bytes(&rawml);
        assert_eq!(actual, expected, "rawml MD5 mismatch for {name}");

        // Verify decrypt/encrypt round-trip preserves rawml
        if name.starts_with("sample-drm") {
            m.drm_decrypt()
                .unwrap_or_else(|e| panic!("drm_decrypt failed for {name}: {e}"));
            let out_bytes = write_to_vec(&mut m)
                .unwrap_or_else(|e| panic!("write_to_vec failed after decrypt for {name}: {e}"));
            let m2 = mobi::load_bytes(&out_bytes).unwrap();
            assert!(!m2.is_encrypted());
            let rawml2 = m2.get_rawml().unwrap();
            assert_eq!(
                md5_of_bytes(&rawml2),
                expected,
                "decrypted rawml mismatch for {name}"
            );
        } else {
            if m.is_hybrid() {
                m.remove_hybrid_part(false)
                    .unwrap_or_else(|e| panic!("remove_hybrid_part failed for {name}: {e}"));
            }
            m.drm_addvoucher(Some("B001XXXXXXXXXXXX"), -1, -1, &[])
                .unwrap_or_else(|e| panic!("drm_addvoucher failed for {name}: {e}"));
            m.drm_encrypt()
                .unwrap_or_else(|e| panic!("drm_encrypt failed for {name}: {e}"));
            let out_bytes = write_to_vec(&mut m)
                .unwrap_or_else(|e| panic!("write_to_vec failed after encrypt for {name}: {e}"));
            let mut m2 = mobi::load_bytes(&out_bytes).unwrap();
            if m2.rh.as_ref().map(|r| r.encryption_type) == Some(mobi::MOBI_ENCRYPTION_V2) {
                m2.drm_setkey_serial("B001XXXXXXXXXXXX")
                    .unwrap_or_else(|e| panic!("drm_setkey_serial failed for {name}: {e}"));
            }
            let rawml2 = m2.get_rawml().unwrap();
            assert_eq!(
                md5_of_bytes(&rawml2),
                expected,
                "encrypted->read rawml mismatch for {name}"
            );
        }

        tested += 1;
    }
    assert_eq!(tested, 11, "Expected 11 .mobi samples");
}
