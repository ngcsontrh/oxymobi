//! Custom extensible CLI for oxymobi (`mobix`).
//!
//! Kept separate from `mobitool`/`mobidrm`/`mobimeta` so those tools stay
//! 1:1 with `bfabiszewski/libmobi`. Add new custom subcommands in `main`.

#[path = "common.rs"]
mod common;

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use common::{
    create_path, dir_exists, libmobi_msg, make_directory, set_decryption_key, write_to_dir,
};
use mobi::{FileType, MobiData, load_filename, parse_rawml};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_usage(progname: &str) {
    println!("usage: {progname} <command> [options]");
    println!();
    println!("commands:");
    println!("  txt [options] <file>   export markup chapters to plain .txt files in a folder");
    println!("  help                   show this help message");
    println!("  version                show version and exit");
    println!();
    println!("txt options:");
    println!("  -o <dir>               output directory (default: <filename>_txt)");
    println!("  -p <pid>               set PID for decryption");
    println!("  -P <serial>            set device serial for decryption");
    println!("  -7                     parse KF7 part of hybrid file (default: KF8)");
    println!("  -h                     show this help message");
}

struct TxtOptions {
    outdir: Option<PathBuf>,
    pid: Option<String>,
    serial: Option<String>,
    parse_kf7: bool,
    filename: PathBuf,
}

fn parse_txt_args(args: &[String], progname: &str) -> Result<Option<TxtOptions>, String> {
    let mut outdir: Option<PathBuf> = None;
    let mut pid: Option<String> = None;
    let mut serial: Option<String> = None;
    let mut parse_kf7 = false;
    let mut filename: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage(progname);
                return Ok(None);
            }
            "-o" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "missing directory after -o".to_string())?;
                outdir = Some(PathBuf::from(val));
            }
            "-p" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "missing PID after -p".to_string())?;
                pid = Some(val.clone());
            }
            "-P" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "missing serial after -P".to_string())?;
                serial = Some(val.clone());
            }
            "-7" => parse_kf7 = true,
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown option: {flag}"));
            }
            path => {
                if filename.is_some() {
                    return Err(format!("unexpected extra argument: {path}"));
                }
                filename = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let filename = filename.ok_or_else(|| "missing input filename".to_string())?;
    Ok(Some(TxtOptions {
        outdir,
        pid,
        serial,
        parse_kf7,
        filename,
    }))
}

fn decode_html_entity(entity: &str) -> Option<String> {
    match entity {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        "nbsp" => Some(" ".to_string()),
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                let code = u32::from_str_radix(hex, 16).ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else if let Some(dec) = entity.strip_prefix('#') {
                let code = dec.parse::<u32>().ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else {
                None
            }
        }
    }
}

fn is_block_tag(tag_name: &str) -> bool {
    matches!(
        tag_name,
        "p" | "div"
            | "br"
            | "hr"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "li"
            | "tr"
            | "blockquote"
            | "pre"
            | "section"
            | "article"
            | "header"
            | "footer"
    )
}

fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut skip_tag: Option<&'static str> = None;

    while i < bytes.len() {
        if bytes[i] == b'<'
            && let Some(rel_end) = html[i..].find('>')
        {
            let tag_raw = &html[i + 1..i + rel_end];
            let trimmed = tag_raw.trim();
            let is_closing = trimmed.starts_with('/');
            let name_src = if is_closing {
                trimmed[1..].trim_start()
            } else {
                trimmed
            };
            let tag_name = name_src
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            if let Some(skip) = skip_tag {
                if is_closing && tag_name == skip {
                    skip_tag = None;
                }
            } else if !is_closing && (tag_name == "script" || tag_name == "style") {
                skip_tag = if tag_name == "script" {
                    Some("script")
                } else {
                    Some("style")
                };
            } else if is_block_tag(&tag_name) && !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }

            i += rel_end + 1;
            continue;
        }

        if skip_tag.is_some() {
            if let Some(ch) = html[i..].chars().next() {
                i += ch.len_utf8();
            } else {
                break;
            }
            continue;
        }

        if bytes[i] == b'&'
            && let Some(rel_semi) = html[i + 1..].find(';')
            && rel_semi > 0
            && rel_semi <= 16
        {
            let entity = &html[i + 1..i + 1 + rel_semi];
            if let Some(decoded) = decode_html_entity(entity) {
                out.push_str(&decoded);
                i += rel_semi + 2;
                continue;
            }
        }

        if let Some(ch) = html[i..].chars().next() {
            if ch == '\r' {
                // Skip CR; LF handles line breaks.
            } else if ch == '\n' {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
            } else {
                out.push(ch);
            }
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    let mut normalized = String::with_capacity(out.len());
    let mut blank_run = 0usize;
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run == 1 && !normalized.is_empty() {
                normalized.push('\n');
            }
        } else {
            blank_run = 0;
            normalized.push_str(trimmed);
            normalized.push('\n');
        }
    }
    normalized
}

fn prepare_mobi(filename: &Path, opts: &TxtOptions) -> Result<MobiData, String> {
    let mut m =
        load_filename(filename).map_err(|e| format!("Error loading file ({})", libmobi_msg(&e)))?;

    if opts.parse_kf7
        && m.is_hybrid()
        && m.mh.as_ref().and_then(|mh| mh.version) == Some(8)
        && let Some(kf7) = m.next.take()
    {
        m.rh = kf7.rh;
        m.mh = kf7.mh;
        m.eh = kf7.eh;
        m.use_kf8 = false;
    }

    if opts.pid.is_some() || opts.serial.is_some() {
        set_decryption_key(&mut m, opts.serial.as_deref(), opts.pid.as_deref())
            .map_err(|e| format!("Failed to set decryption key ({})", libmobi_msg(&e)))?;
    }

    Ok(m)
}

fn run_txt(opts: TxtOptions) -> i32 {
    let m = match prepare_mobi(&opts.filename, &opts) {
        Ok(m) => m,
        Err(msg) => {
            eprintln!("{msg}");
            return 1;
        }
    };

    let rawml = match parse_rawml(&m) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Parsing rawml failed ({})", libmobi_msg(&e));
            return 1;
        }
    };

    let outdir = opts
        .outdir
        .unwrap_or_else(|| create_path(&opts.filename, None, "_txt"));
    if !outdir.exists() {
        if !make_directory(&outdir) {
            return 1;
        }
    } else if !dir_exists(&outdir) {
        return 1;
    }

    let mut written = 0usize;
    for part in &rawml.markup {
        if !matches!(part.file_type, FileType::Html | FileType::Unknown) {
            continue;
        }
        let html = String::from_utf8_lossy(&part.data);
        let text = html_to_text(&html);
        if text.trim().is_empty() {
            continue;
        }
        written += 1;
        let name = format!("chapter_{written:04}.txt");
        if !write_to_dir(&outdir, &name, text.as_bytes()) {
            return 1;
        }
    }

    println!("Exported {written} chapter(s) to {}", outdir.display());
    0
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let progname = args
        .first()
        .and_then(|s| Path::new(s).file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mobix".to_string());

    let Some(cmd) = args.get(1) else {
        print_usage(&progname);
        process::exit(1);
    };

    let code = match cmd.as_str() {
        "txt" => match parse_txt_args(&args[2..], &progname) {
            Ok(Some(opts)) => run_txt(opts),
            Ok(None) => 0,
            Err(err) => {
                eprintln!("{err}");
                eprintln!("Run `{progname} help` for usage.");
                1
            }
        },
        "help" | "-h" | "--help" => {
            print_usage(&progname);
            0
        }
        "version" | "-v" | "--version" => {
            println!("{progname} {VERSION}");
            0
        }
        other => {
            eprintln!("Unknown command: {other}");
            print_usage(&progname);
            1
        }
    };

    process::exit(code);
}
