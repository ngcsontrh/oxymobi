use std::fs;
use std::path::Path;
use std::process::Command;

use mobi::util::get_filemeta_by_type;
use mobi::{load_filename, parse_rawml};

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

fn dump_rawml_parts(rawml: &mobi::MobiRawml, dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    for part in &rawml.markup {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("part{:05}.{}", part.uid, fm.extension);
        fs::write(dir.join(name), &part.data).unwrap();
    }
    for part in rawml.flow.iter().skip(1) {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("flow{:05}.{}", part.uid, fm.extension);
        fs::write(dir.join(name), &part.data).unwrap();
    }
    for part in &rawml.resources {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("resource{:05}.{}", part.uid, fm.extension);
        fs::write(dir.join(name), &part.data).unwrap();
    }
}

#[test]
fn verify_all_markup_md5_and_invalid_sample() {
    let base_dir = libmobi_tests_dir();
    let samples_dir = base_dir.join("samples");
    let md5_dir = base_dir.join("md5");
    if !samples_dir.is_dir() || !md5_dir.is_dir() {
        eprintln!(
            "Skipping markup_md5 test: corpus directory not found at {} (set LIBMOBI_TESTS_DIR)",
            base_dir.display()
        );
        return;
    }
    let tmp_root = std::env::temp_dir().join(format!("oxymobi_markup_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_root);
    fs::create_dir_all(&tmp_root).unwrap();

    let mut tested = 0;
    let mut failures = Vec::new();

    let mut entries: Vec<_> = fs::read_dir(&samples_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();

    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if name.ends_with(".fail") {
            let res = load_filename(&path).and_then(|m| parse_rawml(&m));
            assert!(res.is_err(), "Expected error on {name}");
            continue;
        }
        if !name.ends_with(".mobi") {
            continue;
        }
        let sample_md5 = md5_of_file(&path);
        let expected_path = md5_dir.join(format!("{sample_md5}_markup.md5"));
        let expected_text = fs::read_to_string(&expected_path).unwrap();

        let mut m = load_filename(&path).unwrap_or_else(|e| panic!("load {name}: {e}"));
        if name.starts_with("sample-drm_pid") {
            let pid = &name[14..24].replace('^', "*");
            m.drm_setkey(Some(pid)).unwrap();
        }
        let rawml = match parse_rawml(&m) {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{name}: parse_rawml failed: {e}"));
                continue;
            }
        };

        let out_dir = tmp_root.join(&name);
        dump_rawml_parts(&rawml, &out_dir);

        // Run md5sum * via shell so sort/format matches test.sh.in
        let out = Command::new("sh")
            .arg("-c")
            .arg("md5sum *")
            .current_dir(&out_dir)
            .output()
            .unwrap();
        let actual_text = String::from_utf8(out.stdout).unwrap();
        let exp_lines: Vec<String> = expected_text
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let act_lines: Vec<String> = actual_text
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        if exp_lines != act_lines {
            let mut first_diff = String::new();
            let max_l = exp_lines.len().max(act_lines.len());
            for i in 0..max_l {
                if exp_lines.get(i) != act_lines.get(i) {
                    first_diff = format!(
                        "line {}: exp={:?} act={:?} (len exp={} act={})",
                        i + 1,
                        exp_lines.get(i),
                        act_lines.get(i),
                        exp_lines.len(),
                        act_lines.len()
                    );
                    break;
                }
            }
            failures.push(format!("{name}: MD5 mismatch: {first_diff}"));
        }
        tested += 1;
    }

    let _ = fs::remove_dir_all(&tmp_root);
    assert!(
        failures.is_empty(),
        "Markup MD5 failures:\n{}",
        failures.join("\n")
    );
    assert_eq!(tested, 11);
}
