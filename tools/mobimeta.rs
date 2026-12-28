#[path = "common.rs"]
mod common;

use std::env;
use std::path::PathBuf;
use std::process;

use common::{libmobi_msg, print_exth, print_summary, set_decryption_key};
use mobi::util::get_exthtagmeta_by_tag;
use mobi::{ExthTag, ExthType, MobiData, Result, load_filename, write_filename};

#[derive(Clone, Copy)]
enum MetaKey {
    Author,
    Title,
    Publisher,
    Imprint,
    Description,
    Isbn,
    Subject,
    PublishDate,
    Review,
    Contributor,
    Copyright,
    Asin,
    Language,
}

const META_KEYS: &[(&str, MetaKey)] = &[
    ("author", MetaKey::Author),
    ("title", MetaKey::Title),
    ("publisher", MetaKey::Publisher),
    ("imprint", MetaKey::Imprint),
    ("description", MetaKey::Description),
    ("isbn", MetaKey::Isbn),
    ("subject", MetaKey::Subject),
    ("publishdate", MetaKey::PublishDate),
    ("review", MetaKey::Review),
    ("contributor", MetaKey::Contributor),
    ("copyright", MetaKey::Copyright),
    ("asin", MetaKey::Asin),
    ("language", MetaKey::Language),
];

fn lookup_meta(name: &str) -> Option<MetaKey> {
    META_KEYS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

fn apply_named_meta(m: &mut MobiData, cmd: char, key: MetaKey, value: Option<&str>) -> Result<()> {
    match cmd {
        'a' => {
            let v = value.unwrap_or("");
            match key {
                MetaKey::Author => m.meta_add_author(v),
                MetaKey::Title => m.meta_add_title(v),
                MetaKey::Publisher => m.meta_add_publisher(v),
                MetaKey::Imprint => m.meta_add_imprint(v),
                MetaKey::Description => m.meta_add_description(v),
                MetaKey::Isbn => m.meta_add_isbn(v),
                MetaKey::Subject => m.meta_add_subject(v),
                MetaKey::PublishDate => m.meta_add_publishdate(v),
                MetaKey::Review => m.meta_add_review(v),
                MetaKey::Contributor => m.meta_add_contributor(v),
                MetaKey::Copyright => m.meta_add_copyright(v),
                MetaKey::Asin => m.meta_add_asin(v),
                MetaKey::Language => m.meta_add_language(v),
            }
        }
        's' => {
            let v = value.unwrap_or("");
            match key {
                MetaKey::Author => m.meta_set_author(v),
                MetaKey::Title => m.meta_set_title(v),
                MetaKey::Publisher => m.meta_set_publisher(v),
                MetaKey::Imprint => m.meta_set_imprint(v),
                MetaKey::Description => m.meta_set_description(v),
                MetaKey::Isbn => m.meta_set_isbn(v),
                MetaKey::Subject => m.meta_set_subject(v),
                MetaKey::PublishDate => m.meta_set_publishdate(v),
                MetaKey::Review => m.meta_set_review(v),
                MetaKey::Contributor => m.meta_set_contributor(v),
                MetaKey::Copyright => m.meta_set_copyright(v),
                MetaKey::Asin => m.meta_set_asin(v),
                MetaKey::Language => m.meta_set_language(v),
            }
        }
        'd' => {
            match key {
                MetaKey::Author => m.meta_delete_author(),
                MetaKey::Title => m.meta_delete_title()?,
                MetaKey::Publisher => m.meta_delete_publisher(),
                MetaKey::Imprint => m.meta_delete_imprint(),
                MetaKey::Description => m.meta_delete_description(),
                MetaKey::Isbn => m.meta_delete_isbn(),
                MetaKey::Subject => m.meta_delete_subject(),
                MetaKey::PublishDate => m.meta_delete_publishdate(),
                MetaKey::Review => m.meta_delete_review(),
                MetaKey::Contributor => m.meta_delete_contributor(),
                MetaKey::Copyright => m.meta_delete_copyright(),
                MetaKey::Asin => m.meta_delete_asin(),
                MetaKey::Language => m.meta_delete_language(),
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn add_numeric_exth(m: &mut MobiData, tag: u32, value: &str) -> Result<()> {
    if let Some(known) = ExthTag::from_u32(tag) {
        let meta = get_exthtagmeta_by_tag(known);
        if meta.exth_type == ExthType::Numeric
            && let Ok(num) = value.parse::<u32>()
        {
            return m.add_exthrecord_u32(known, num);
        }
    }
    m.add_exthrecord_raw(tag, value.as_bytes())
}

enum Action {
    Named {
        cmd: char,
        key: MetaKey,
        value: Option<String>,
    },
    Numeric {
        cmd: char,
        tag: u32,
        value: Option<String>,
    },
}

fn print_usage(progname: &str) {
    let base = progname.rsplit('/').next().unwrap_or(progname);
    println!(
        "usage: {base} [-a | -s meta=value[,meta=value,...]] [-d meta[,meta,...]] [-p pid] [-P serial] [-hv] filein [fileout]"
    );
    println!("       without arguments prints document metadata and exits");
    println!("       -a ?           list valid meta named keys");
    println!("       -a meta=value  add metadata");
    println!("       -d meta        delete metadata");
    println!("       -s meta=value  set metadata");
    println!("       -p pid         set pid for decryption");
    println!("       -P serial      set device serial for decryption");
    println!("       -h             show this usage summary and exit");
    println!("       -v             show version and exit");
}

fn print_valid_keys() {
    println!("Valid named meta keys:");
    for (name, _) in META_KEYS {
        println!("   {name}");
    }
    println!();
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let progname = args.first().map(String::as_str).unwrap_or("mobimeta");
    if args.len() < 2 {
        print_usage(progname);
        process::exit(1);
    }

    let mut actions: Vec<Action> = Vec::new();
    let mut pid: Option<String> = None;
    let mut serial: Option<String> = None;
    let mut files: Vec<PathBuf> = Vec::new();

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            for f in &args[i + 1..] {
                files.push(PathBuf::from(f));
            }
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            files.push(PathBuf::from(arg));
            i += 1;
            continue;
        }
        let bytes = arg.as_bytes();
        if bytes.len() >= 2 {
            let j = 1;
            let ch = bytes[j] as char;
            match ch {
                'v' => {
                    println!("mobimeta (oxymobi) {}", mobi::version());
                    process::exit(0);
                }
                'h' => {
                    print_usage(progname);
                    process::exit(1);
                }
                'a' | 'd' | 's' | 'p' | 'P' => {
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
                        'p' => pid = Some(val),
                        'P' => serial = Some(val),
                        'a' | 'd' | 's' => {
                            for pair in val.split(',') {
                                if pair.is_empty() {
                                    continue;
                                }
                                let (token, value) = match pair.split_once('=') {
                                    Some((k, v)) => (k, Some(v)),
                                    None => (pair, None),
                                };
                                if let Some(key) = lookup_meta(token) {
                                    if ch != 'd' && value.is_none_or(str::is_empty) {
                                        println!("Missing value for suboption '{token}'\n");
                                        print_usage(progname);
                                        process::exit(1);
                                    }
                                    actions.push(Action::Named {
                                        cmd: ch,
                                        key,
                                        value: value.map(str::to_string),
                                    });
                                } else if !token.is_empty()
                                    && token.bytes().all(|b| b.is_ascii_digit())
                                {
                                    let Ok(tag_num) = token.parse::<u32>() else {
                                        println!("Invalid EXTH tag number: {token}");
                                        process::exit(1);
                                    };
                                    if ch != 'd' && value.is_none_or(str::is_empty) {
                                        println!("Missing value for suboption '{token}'\n");
                                        print_usage(progname);
                                        process::exit(1);
                                    }
                                    actions.push(Action::Numeric {
                                        cmd: ch,
                                        tag: tag_num,
                                        value: value.map(str::to_string),
                                    });
                                } else if token == "?" {
                                    print_valid_keys();
                                    process::exit(0);
                                } else {
                                    println!("Unknown meta: {token}");
                                    print_valid_keys();
                                    print_usage(progname);
                                    process::exit(1);
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                other => {
                    if other.is_ascii_graphic() {
                        println!("Unknown option `-{other}'");
                    } else {
                        println!("Unknown option character `\\x{:x}'", other as u32);
                    }
                    print_usage(progname);
                    process::exit(1);
                }
            }
        }
        i += 1;
    }

    if files.is_empty() {
        println!("Missing filename");
        print_usage(progname);
        process::exit(1);
    }
    let infile = &files[0];
    let outfile = if files.len() >= 2 {
        &files[1]
    } else {
        &files[0]
    };

    let mut m = match load_filename(infile) {
        Ok(m) => m,
        Err(e) => {
            println!("Error loading file ({})", libmobi_msg(&e));
            process::exit(1);
        }
    };

    if (pid.is_some() || serial.is_some())
        && set_decryption_key(&mut m, serial.as_deref(), pid.as_deref()).is_err()
    {
        process::exit(1);
    }

    if actions.is_empty() {
        print_summary(&m);
        print_exth(&m);
        return;
    }

    for action in actions {
        let res = match action {
            Action::Named { cmd, key, value } => {
                apply_named_meta(&mut m, cmd, key, value.as_deref())
            }
            Action::Numeric { cmd, tag, value } => match cmd {
                'a' => add_numeric_exth(&mut m, tag, value.as_deref().unwrap_or("")),
                'd' => {
                    m.delete_exthrecord_by_tag_u32(tag);
                    Ok(())
                }
                's' => {
                    m.delete_exthrecord_by_tag_u32(tag);
                    add_numeric_exth(&mut m, tag, value.as_deref().unwrap_or(""))
                }
                _ => Ok(()),
            },
        };
        if let Err(e) = res {
            println!("Metadata modification failed ({})", libmobi_msg(&e));
            process::exit(1);
        }
    }

    println!("Saving {}...", outfile.display());
    if let Err(e) = write_filename(outfile, &mut m) {
        println!("Error writing file ({})", libmobi_msg(&e));
        process::exit(1);
    }
}
