//! Shared helpers for the `mobitool`, `mobidrm`, and `mobimeta` CLI binaries.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use mobi::util::{decode_exthvalue, get_exthtagmeta_by_tag, get_locale_string};
use mobi::{
    Encoding, ExthTag, ExthType, MOBI_ENCRYPTION_V1, MOBI_NOTSET, MobiData, MobiError,
    write_filename,
};

pub fn libmobi_msg(err: &MobiError) -> String {
    err.to_string()
}

pub fn split_fullpath(path: &Path) -> (PathBuf, String) {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (dir, stem)
}

pub fn create_path(fullpath: &Path, outdir: Option<&Path>, suffix: &str) -> PathBuf {
    let (dir, stem) = split_fullpath(fullpath);
    let base = outdir.unwrap_or(dir.as_path());
    base.join(format!("{stem}{suffix}"))
}

pub fn dir_exists(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(meta) => {
            if meta.is_dir() {
                true
            } else {
                println!("Path \"{}\" is not a directory", path.display());
                false
            }
        }
        Err(e) => {
            println!("Path \"{}\" is not accessible ({})", path.display(), e);
            false
        }
    }
}

pub fn make_directory(path: &Path) -> bool {
    match fs::create_dir_all(path) {
        Ok(()) => true,
        Err(e) => {
            println!("Creating directory \"{}\" failed ({})", path.display(), e);
            false
        }
    }
}

pub fn write_file(data: &[u8], path: &Path) -> bool {
    match fs::write(path, data) {
        Ok(()) => true,
        Err(e) => {
            println!("Could not write file \"{}\" ({})", path.display(), e);
            false
        }
    }
}

pub fn write_to_dir(dir: &Path, name: &str, data: &[u8]) -> bool {
    write_file(data, &dir.join(name))
}

pub fn format_unix_utc(secs: i64) -> String {
    // Howard Hinnant's civil_from_days algorithm (no libc dependency).
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
    let sec = tod % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{min:02}:{sec:02} UTC")
}

pub fn print_summary(m: &MobiData) {
    if let Some(title) = m.meta_get_title() {
        println!("Title: {title}");
    }
    if let Some(author) = m.meta_get_author() {
        println!("Author: {author}");
    }
    let mut major = 0u32;
    let mut minor = 0u32;
    let mut build = 0u32;
    let mut is_calibre = false;
    if let Some(contributor) = m.meta_get_contributor() {
        if let Some(rest) = contributor.strip_prefix("calibre (") {
            is_calibre = true;
            let ver = rest.split(')').next().unwrap_or("");
            let mut it = ver.split('.');
            major = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            minor = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            build = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else {
            println!("Contributor: {contributor}");
        }
    }
    if let Some(subject) = m.meta_get_subject() {
        println!("Subject: {subject}");
    }
    if let Some(publisher) = m.meta_get_publisher() {
        println!("Publisher: {publisher}");
    }
    if let Some(date) = m.meta_get_publishdate() {
        println!("Publishing date: {date}");
    }
    if let Some(description) = m.meta_get_description() {
        println!("Description: {description}");
    }
    if let Some(review) = m.meta_get_review() {
        println!("Review: {review}");
    }
    if let Some(imprint) = m.meta_get_imprint() {
        println!("Imprint: {imprint}");
    }
    if let Some(copyright) = m.meta_get_copyright() {
        println!("Copyright: {copyright}");
    }
    if let Some(isbn) = m.meta_get_isbn() {
        println!("ISBN: {isbn}");
    }
    if let Some(asin) = m.meta_get_asin() {
        println!("ASIN: {asin}");
    }
    if let Some(language) = m.meta_get_language() {
        print!("Language: {language}");
        if let Some(enc) = m.mh.as_ref().and_then(|mh| mh.text_encoding) {
            match enc {
                Encoding::Cp1252 => print!(" (cp1252)"),
                Encoding::Utf8 => print!(" (utf8)"),
                Encoding::Utf16 => {}
            }
        }
        println!();
    }
    if m.is_dictionary() {
        print!("Dictionary");
        if let Some(mh) = m.mh.as_ref()
            && let (Some(lin), Some(lout)) = (mh.dict_input_lang, mh.dict_output_lang)
            && lin != 0
            && lout != 0
        {
            let s_in = get_locale_string(lin).unwrap_or("unknown");
            let s_out = get_locale_string(lout).unwrap_or("unknown");
            print!(": {s_in} => {s_out}");
        }
        println!();
    }
    println!("__");
    if let Some(ph) = m.ph.as_ref() {
        if &ph.db_type == b"TEXt" {
            if &ph.creator == b"TlDc" {
                println!("TealDoc");
            } else {
                println!("PalmDoc");
            }
        } else {
            print!("Mobi version: {}", m.get_fileversion());
            if m.is_hybrid()
                && let Some(next) = m.next.as_ref()
            {
                let next_ver = next.mh.as_ref().and_then(|mh| mh.version).unwrap_or(1);
                if next_ver != MOBI_NOTSET {
                    print!(" (hybrid with version {next_ver})");
                }
            }
            println!();
        }
    }
    if m.is_replica() {
        println!("Print Replica");
    }
    if m.is_encrypted() {
        println!("Document is encrypted");
    }
    if is_calibre {
        println!("Creator software: calibre {major}.{minor}.{build}");
    } else if let Some(exth) = m.get_exthrecord_by_tag(ExthTag::CreatorSoft) {
        print!("Creator software: ");
        let creator = decode_exthvalue(&exth.data);
        if let Some(e) = m.get_exthrecord_by_tag(ExthTag::CreatorMajor) {
            major = decode_exthvalue(&e.data);
        }
        if let Some(e) = m.get_exthrecord_by_tag(ExthTag::CreatorMinor) {
            minor = decode_exthvalue(&e.data);
        }
        if let Some(e) = m.get_exthrecord_by_tag(ExthTag::CreatorBuild) {
            build = decode_exthvalue(&e.data);
        }
        if major == 2
            && minor == 9
            && build == 0
            && let Some(e) = m.get_exthrecord_by_tag(ExthTag::CreatorBuildRev)
            && m.decode_exthstring(&e.data).as_deref() == Some("0730-890adc2")
        {
            is_calibre = true;
        }
        match creator {
            0 => print!("mobipocket reader {major}.{minor}.{build}"),
            1 | 101 => print!("mobigen {major}.{minor}.{build}"),
            2 => print!("mobipocket creator {major}.{minor}.{build}"),
            200 => {
                print!("kindlegen {major}.{minor}.{build} (windows)");
                if is_calibre {
                    print!(" or calibre");
                }
            }
            201 => {
                print!("kindlegen {major}.{minor}.{build} (linux)");
                if (major == 1 && minor == 2 && build == 33307)
                    || (major == 2 && minor == 0 && build == 101)
                    || is_calibre
                {
                    print!(" or calibre");
                }
            }
            202 => {
                print!("kindlegen {major}.{minor}.{build} (mac)");
                if is_calibre {
                    print!(" or calibre");
                }
            }
            _ => print!("unknown"),
        }
        println!();
    }
}

pub fn print_exth(m: &MobiData) {
    if m.eh.is_empty() {
        return;
    }
    println!("\nEXTH records:");
    for curr in &m.eh {
        match ExthTag::from_u32(curr.tag) {
            None => {
                let mut s = String::new();
                for &b in &curr.data {
                    if b.is_ascii_graphic() || b == b' ' {
                        s.push(b as char);
                    } else {
                        break;
                    }
                }
                let val32 = decode_exthvalue(&curr.data);
                println!("Unknown ({}): {s} ({val32})", curr.tag);
            }
            Some(tag_enum) => {
                let meta = get_exthtagmeta_by_tag(tag_enum);
                match meta.exth_type {
                    ExthType::Numeric => {
                        let val32 = decode_exthvalue(&curr.data);
                        println!("{} ({}): {val32}", meta.name, curr.tag);
                    }
                    ExthType::String => {
                        if let Some(s) = m.decode_exthstring(&curr.data) {
                            println!("{} ({}): {s}", meta.name, curr.tag);
                        }
                    }
                    ExthType::Binary => {
                        let mut hex = String::with_capacity(curr.data.len() * 2);
                        for &b in &curr.data {
                            use std::fmt::Write;
                            let _ = write!(&mut hex, "{b:02x}");
                        }
                        println!("{} ({}): 0x{hex}", meta.name, curr.tag);
                    }
                }
            }
        }
    }
}

pub fn set_decryption_pid(m: &mut MobiData, pid: &str) -> Result<(), MobiError> {
    print!("\nVerifying PID {pid}...");
    match m.drm_setkey(Some(pid)) {
        Ok(()) => {
            println!("ok");
            Ok(())
        }
        Err(e) => {
            println!("failed ({})", libmobi_msg(&e));
            Err(e)
        }
    }
}

pub fn set_decryption_serial(m: &mut MobiData, serial: &str) -> Result<(), MobiError> {
    print!("\nVerifying serial {serial}... ");
    match m.drm_setkey_serial(serial) {
        Ok(()) => {
            println!("ok");
            Ok(())
        }
        Err(e) => {
            println!("failed ({})", libmobi_msg(&e));
            Err(e)
        }
    }
}

pub fn set_decryption_key(
    m: &mut MobiData,
    serial: Option<&str>,
    pid: Option<&str>,
) -> Result<(), MobiError> {
    if pid.is_none() && serial.is_none() {
        return Ok(());
    }
    if !m.is_encrypted() {
        println!("\nDocument is not encrypted, ignoring PID/serial");
        return Ok(());
    }
    if m.rh.as_ref().map(|r| r.encryption_type) == Some(MOBI_ENCRYPTION_V1) {
        println!("\nEncryption type 1, ignoring PID/serial");
        return Ok(());
    }
    let mut last_err = Ok(());
    if let Some(p) = pid {
        match set_decryption_pid(m, p) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Err(e),
        }
    }
    if let Some(s) = serial {
        last_err = set_decryption_serial(m, s);
    }
    last_err
}

pub fn save_mobi(m: &mut MobiData, fullpath: &Path, outdir: Option<&Path>, suffix: &str) -> bool {
    let ext = if m.get_fileversion() >= 8 {
        "azw3"
    } else {
        "mobi"
    };
    let outfile = create_path(fullpath, outdir, &format!("-{suffix}.{ext}"));
    println!("Saving {}...", outfile.display());
    if let Err(e) = write_filename(&outfile, m) {
        println!("Error writing file ({})", libmobi_msg(&e));
        return false;
    }
    true
}
