#[path = "common.rs"]
mod common;

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use common::{
    dir_exists, format_unix_utc, libmobi_msg, print_summary, save_mobi, set_decryption_pid,
    set_decryption_serial,
};
use mobi::util::decode_exthvalue;
use mobi::{ExthTag, MOBI_ENCRYPTION_V1, MOBI_ENCRYPTION_V2, MobiData, load_filename};

const VOUCHERS_COUNT_MAX: usize = 20;
const DUMMY_WATERMARK: &[u8] = b"aHR0cHM6Ly9naXRodWIuY29tL2JmYWJpc3pld3NraS9saWJtb2Jp";

#[derive(Default)]
struct Options {
    decrypt: bool,
    encrypt: bool,
    expiry: bool,
    pids: Vec<String>,
    serials: Vec<String>,
    valid_from: Option<i64>,
    valid_to: Option<i64>,
    outdir: Option<PathBuf>,
    filename: Option<PathBuf>,
}

fn print_usage(progname: &str) {
    println!(
        "usage: {progname} [-d | -e] [-hv] [-p pid] [-f date] [-t date] [-s serial] [-o dir] filename"
    );
    println!("       without arguments prints document metadata and exits\n");
    println!("       Decrypt options:");
    println!("       -d        decrypt (required)");
    println!("       -p pid    set decryption pid (may be specified multiple times)");
    println!("       -s serial set device serial (may be specified multiple times)\n");
    println!("       Encrypt options:");
    println!("       -e        encrypt (required)");
    println!("       -s serial set device serial (may be specified multiple times)");
    println!(
        "       -f date   set validity period from date (yyyy-mm-dd) when encrypting (inclusive)"
    );
    println!(
        "       -t date   set validity period to date (yyyy-mm-dd) when encrypting (inclusive)\n"
    );
    println!("       Common options:");
    println!("       -o dir    save output to dir folder");
    println!("       -h        show this usage summary and exit");
    println!("       -v        show version and exit");
}

fn parse_date(date_str: &str, end_of_day: bool) -> Option<i64> {
    let mut parts = date_str.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || year < 1000
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    // Howard Hinnant's days_from_civil algorithm (UTC).
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    let secs_in_day = if end_of_day {
        23 * 3600 + 59 * 60 + 59
    } else {
        0
    };
    Some(days * 86_400 + secs_in_day)
}

fn do_encrypt(m: &mut MobiData, opts: &Options, use_kf8: bool) -> bool {
    if m.is_hybrid() {
        if let Err(e) = m.remove_hybrid_part(!use_kf8) {
            println!("Error removing hybrid part ({})", libmobi_msg(&e));
            return false;
        }
        println!(
            "\nProcessing file version {} from hybrid file",
            m.get_fileversion()
        );
    }

    let amazonkeys = [
        ExthTag::Watermark,
        ExthTag::TtsDisable,
        ExthTag::ClippingLimit,
        ExthTag::ReadForFree,
        ExthTag::Rental,
        ExthTag::Unk407,
    ];
    let mut tamperkeys: Vec<ExthTag> = Vec::new();
    if m.get_fileversion() >= 4 && !m.eh.is_empty() {
        if m.get_exthrecord_by_tag(ExthTag::Watermark).is_none()
            && let Err(e) = m.add_exthrecord(ExthTag::Watermark, DUMMY_WATERMARK)
        {
            println!("Error adding watermark ({})", libmobi_msg(&e));
            return false;
        }
        tamperkeys.push(amazonkeys[0]);
        for &tag in &amazonkeys[1..] {
            if m.get_exthrecord_by_tag(tag).is_some() {
                tamperkeys.push(tag);
            }
        }
    }

    let valid_from = opts.valid_from.unwrap_or(-1);
    let valid_to = opts.valid_to.unwrap_or(-1);

    if opts.serials.is_empty() {
        if let Err(e) = m.drm_addvoucher(None, valid_from, valid_to, &tamperkeys) {
            println!("Error adding encryption voucher ({})", libmobi_msg(&e));
            return false;
        }
    } else {
        for serial in &opts.serials {
            if let Err(e) = m.drm_addvoucher(Some(serial), valid_from, valid_to, &tamperkeys) {
                println!("Error adding encryption voucher ({})", libmobi_msg(&e));
                return false;
            }
        }
    }

    if let Err(e) = m.drm_encrypt() {
        println!("Error encrypting document ({})", libmobi_msg(&e));
        return false;
    }

    let enc_type = m.rh.as_ref().map(|r| r.encryption_type).unwrap_or(0);
    println!("Encrypting with encryption type {enc_type}");
    if enc_type == MOBI_ENCRYPTION_V1 && !opts.serials.is_empty() {
        println!(
            "Warning! Encryption with device serial number is not supported with this encryption scheme. Skipping serial..."
        );
    }
    if let Some(vf) = opts.valid_from {
        println!("Drm validity period from {}", format_unix_utc(vf));
    }
    if let Some(vt) = opts.valid_to {
        println!("Drm validity period to {}", format_unix_utc(vt));
    }
    true
}

fn do_decrypt(m: &mut MobiData, opts: &Options) -> bool {
    if let Some(exth) = m.get_exthrecord_by_tag(ExthTag::Rental)
        && decode_exthvalue(&exth.data) != 0
    {
        println!("Can't remove DRM from rented documents");
        return false;
    }
    let encryption_type = m.rh.as_ref().map(|r| r.encryption_type).unwrap_or(0);
    println!("Removing encryption type {encryption_type}");
    let mut has_key = false;
    for pid in &opts.pids {
        if set_decryption_pid(m, pid).is_ok() {
            has_key = true;
            break;
        }
    }
    if !has_key {
        for serial in &opts.serials {
            if set_decryption_serial(m, serial).is_ok() {
                break;
            }
        }
    }
    if let Err(e) = m.drm_decrypt() {
        println!("Error decrypting document ({})", libmobi_msg(&e));
        return false;
    }
    if encryption_type == MOBI_ENCRYPTION_V2 {
        let drmkeys = [
            ExthTag::TamperKeys,
            ExthTag::Watermark,
            ExthTag::TtsDisable,
            ExthTag::ClippingLimit,
            ExthTag::ReadForFree,
            ExthTag::Rental,
            ExthTag::Unk407,
        ];
        for tag in drmkeys {
            m.delete_exthrecord_by_tag(tag);
        }
    }
    true
}

fn run_once(fullpath: &Path, opts: &Options, use_kf8: bool, print_info: bool) -> Result<bool, ()> {
    let mut m = match load_filename(fullpath) {
        Ok(m) => m,
        Err(e) => {
            println!("Error while loading document ({})", libmobi_msg(&e));
            return Err(());
        }
    };
    if print_info {
        print_summary(&m);
    }
    let is_hybrid = m.is_hybrid();
    let suffix = if opts.encrypt {
        if m.is_encrypted() {
            println!("Document is already encrypted");
            return Err(());
        }
        if !do_encrypt(&mut m, opts, use_kf8) {
            return Err(());
        }
        "encrypted"
    } else {
        if !m.is_encrypted() {
            println!("Document is not encrypted");
            return Err(());
        }
        if !do_decrypt(&mut m, opts) {
            return Err(());
        }
        "decrypted"
    };
    if !save_mobi(&mut m, fullpath, opts.outdir.as_deref(), suffix) {
        return Err(());
    }
    Ok(is_hybrid)
}

fn parse_args() -> Options {
    let args: Vec<String> = env::args().collect();
    let progname = args.first().map(String::as_str).unwrap_or("mobidrm");
    if args.len() < 2 {
        print_usage(progname);
        process::exit(1);
    }

    let mut opts = Options::default();
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            i += 1;
            if i < args.len() {
                opts.filename = Some(PathBuf::from(&args[i]));
            }
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            opts.filename = Some(PathBuf::from(arg));
            break;
        }
        let bytes = arg.as_bytes();
        let mut j = 1;
        while j < bytes.len() {
            let ch = bytes[j] as char;
            match ch {
                'd' => {
                    if opts.encrypt {
                        println!("Options -d and -e can't be used together.");
                        process::exit(1);
                    }
                    opts.decrypt = true;
                }
                'e' => {
                    if opts.decrypt {
                        println!("Options -d and -e can't be used together.");
                        process::exit(1);
                    }
                    opts.encrypt = true;
                }
                'v' => {
                    println!("mobidrm (oxymobi) {}", mobi::version());
                    process::exit(0);
                }
                'h' => {
                    print_usage(progname);
                    process::exit(0);
                }
                'f' | 'o' | 'p' | 's' | 't' => {
                    let val = if j + 1 < bytes.len() {
                        arg[j + 1..].to_string()
                    } else {
                        i += 1;
                        if i >= args.len() {
                            println!("Option -{ch} requires an argument.");
                            process::exit(1);
                        }
                        args[i].clone()
                    };
                    if val.len() == 2 && val.starts_with('-') {
                        println!("Option -{ch} requires an argument.");
                        process::exit(1);
                    }
                    match ch {
                        'f' => match parse_date(&val, false) {
                            Some(ts) => {
                                opts.valid_from = Some(ts);
                                opts.expiry = true;
                            }
                            None => {
                                println!("Wrong valid from date format, use ISO 8601 yyyy-mm-dd");
                                process::exit(1);
                            }
                        },
                        't' => match parse_date(&val, true) {
                            Some(ts) => {
                                opts.valid_to = Some(ts);
                                opts.expiry = true;
                            }
                            None => {
                                println!("Wrong valid to date format, use ISO 8601 yyyy-mm-dd");
                                process::exit(1);
                            }
                        },
                        'o' => {
                            let p = PathBuf::from(&val);
                            if !dir_exists(&p) {
                                println!("Output directory is not valid");
                                process::exit(1);
                            }
                            opts.outdir = Some(p);
                        }
                        'p' => {
                            if opts.pids.len() < VOUCHERS_COUNT_MAX {
                                opts.pids.push(val);
                            } else {
                                println!("Maximum PIDs count reached, skipping PID...");
                            }
                        }
                        's' => {
                            if opts.serials.len() < VOUCHERS_COUNT_MAX {
                                opts.serials.push(val);
                            } else {
                                println!(
                                    "Maximum serial numbers count reached, skipping serial..."
                                );
                            }
                        }
                        _ => unreachable!(),
                    }
                    break;
                }
                other => {
                    if other.is_ascii_graphic() {
                        eprintln!("Unknown option `-{other}'");
                    } else {
                        eprintln!("Unknown option character `\\x{:x}'", other as u32);
                    }
                    print_usage(progname);
                    process::exit(1);
                }
            }
            j += 1;
        }
        i += 1;
    }

    if opts.filename.is_none() {
        println!("Missing filename");
        print_usage(progname);
        process::exit(1);
    }
    if !opts.decrypt && !opts.encrypt {
        println!("One of -d (decrypt) and -e (encrypt) options is required");
        print_usage(progname);
        process::exit(1);
    }
    if !opts.encrypt && opts.expiry {
        println!("Expiration flags can only be used with -e (encrypt)");
        print_usage(progname);
        process::exit(1);
    }
    if !opts.decrypt && !opts.pids.is_empty() {
        println!("PID can only be used with -d (decrypt)");
        print_usage(progname);
        process::exit(1);
    }
    opts
}

fn main() {
    let opts = parse_args();
    let Some(fullpath) = opts.filename.as_ref() else {
        process::exit(1);
    };

    let is_hybrid = match run_once(fullpath, &opts, false, true) {
        Ok(h) => h,
        Err(()) => process::exit(1),
    };
    if opts.encrypt && is_hybrid {
        let _ = run_once(fullpath, &opts, true, false);
    }
}
