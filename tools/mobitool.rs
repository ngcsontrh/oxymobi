#[path = "common.rs"]
mod common;

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use common::{
    create_path, dir_exists, format_unix_utc, libmobi_msg, make_directory, print_exth,
    print_summary, save_mobi, set_decryption_key, split_fullpath, write_file, write_to_dir,
};
use mobi::util::{
    crc32, decode_exthvalue, get_filemeta_by_type, get_locale_string, pdbtime_to_unix,
};
use mobi::{
    ExthTag, FileType, MOBI_TITLE_SIZEMAX, MobiData, MobiRawml, load_filename, parse_rawml,
};

const EPUB_CONTAINER: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n\
  <rootfiles>\n\
    <rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n\
  </rootfiles>\n\
</container>";
const EPUB_MIMETYPE: &[u8] = b"application/epub+zip";

#[derive(Default)]
struct Options {
    dump_cover: bool,
    dump_rawml: bool,
    create_epub: bool,
    print_extended_meta: bool,
    print_rec_meta: bool,
    dump_rec: bool,
    parse_kf7: bool,
    dump_parts: bool,
    extract_source: bool,
    split: bool,
    outdir: Option<PathBuf>,
    pid: Option<String>,
    serial: Option<String>,
    filename: Option<PathBuf>,
}

fn print_usage(progname: &str) {
    println!("usage: {progname} [-cdehimrstvx7] [-o dir] [-p pid] [-P serial] filename");
    println!("       without arguments prints document metadata and exits");
    println!("       -c        dump cover");
    println!("       -d        dump rawml text record");
    println!("       -e        create EPUB file (with -s will dump EPUB source)");
    println!("       -h        show this usage summary and exit");
    println!("       -i        print detailed metadata");
    println!("       -m        print records metadata");
    println!("       -o dir    save output to dir folder");
    println!("       -p pid    set pid for decryption");
    println!("       -P serial set device serial for decryption");
    println!("       -r        dump raw records");
    println!("       -s        dump recreated source files");
    println!("       -t        split hybrid file into two parts");
    println!("       -v        show version and exit");
    println!("       -x        extract conversion source and log (if present)");
    println!("       -7        parse KF7 part of hybrid file (by default KF8 part is parsed)");
}

fn print_meta(m: &MobiData) {
    if let Some(full_name) = m.get_fullname(MOBI_TITLE_SIZEMAX)
        && m.mh.as_ref().and_then(|mh| mh.full_name.as_ref()).is_some()
    {
        println!("\nFull name: {full_name}");
    }
    if let Some(ph) = m.ph.as_ref() {
        println!("\nPalm doc header:");
        println!("name: {}", ph.name);
        println!("attributes: {}", ph.attributes);
        println!("version: {}", ph.version);
        println!("ctime: {}", format_unix_utc(pdbtime_to_unix(ph.ctime)));
        println!("mtime: {}", format_unix_utc(pdbtime_to_unix(ph.mtime)));
        println!("btime: {}", format_unix_utc(pdbtime_to_unix(ph.btime)));
        println!("mod_num: {}", ph.mod_num);
        println!("appinfo_offset: {}", ph.appinfo_offset);
        println!("sortinfo_offset: {}", ph.sortinfo_offset);
        println!("type: {}", String::from_utf8_lossy(&ph.db_type));
        println!("creator: {}", String::from_utf8_lossy(&ph.creator));
        println!("uid: {}", ph.uid);
        println!("next_rec: {}", ph.next_rec);
        println!("rec_count: {}", ph.rec_count);
    }
    if let Some(rh) = m.rh.as_ref() {
        println!("\nRecord 0 header:");
        println!("compression type: {}", rh.compression_type);
        println!("text length: {}", rh.text_length);
        println!("text record count: {}", rh.text_record_count);
        println!("text record size: {}", rh.text_record_size);
        println!("encryption type: {}", rh.encryption_type);
        println!("unknown: {}", rh.unknown1);
    }
    if let Some(mh) = m.mh.as_ref() {
        println!("\nMOBI header:");
        let magic = String::from_utf8_lossy(&mh.mobi_magic);
        println!("identifier: {}", magic.trim_end_matches('\0'));
        let print_opt = |label: &str, v: Option<u32>| {
            if let Some(val) = v {
                println!("{label}: {val}");
            }
        };
        let print_locale = |label: &str, v: Option<u32>| {
            if let Some(val) = v {
                let s = get_locale_string(val).unwrap_or("unknown");
                println!("{label}: {s} ({val})");
            }
        };
        print_opt("header length", mh.header_length);
        print_opt("mobi type", mh.mobi_type);
        print_opt("text encoding", mh.text_encoding.map(|e| e as u32));
        print_opt("unique id", mh.uid);
        print_opt("file version", mh.version);
        print_opt("orth index", mh.orth_index);
        print_opt("infl index", mh.infl_index);
        print_opt("names index", mh.names_index);
        print_opt("keys index", mh.keys_index);
        print_opt("extra0 index", mh.extra0_index);
        print_opt("extra1 index", mh.extra1_index);
        print_opt("extra2 index", mh.extra2_index);
        print_opt("extra3 index", mh.extra3_index);
        print_opt("extra4 index", mh.extra4_index);
        print_opt("extra5 index", mh.extra5_index);
        print_opt("non text index", mh.non_text_index);
        print_opt("full name offset", mh.full_name_offset);
        print_opt("full name length", mh.full_name_length);
        print_locale("locale", mh.locale);
        print_locale("dict input lang", mh.dict_input_lang);
        print_locale("dict output lang", mh.dict_output_lang);
        print_opt("minimal version", mh.min_version);
        print_opt("first image index", mh.image_index);
        print_opt("huffman record offset", mh.huff_rec_index);
        print_opt("huffman records count", mh.huff_rec_count);
        print_opt("DATP record offset", mh.datp_rec_index);
        print_opt("DATP records count", mh.datp_rec_count);
        print_opt("EXTH flags", mh.exth_flags);
        print_opt("unknown", mh.unknown6);
        print_opt("drm offset", mh.drm_offset);
        print_opt("drm count", mh.drm_count);
        print_opt("drm size", mh.drm_size);
        print_opt("drm flags", mh.drm_flags);
        print_opt("first text index", mh.first_text_index.map(u32::from));
        print_opt("last text index", mh.last_text_index.map(u32::from));
        print_opt("FDST offset", mh.fdst_index);
        print_opt("FDST count", mh.fdst_section_count);
        print_opt("FCIS index", mh.fcis_index);
        print_opt("FCIS count", mh.fcis_count);
        print_opt("FLIS index", mh.flis_index);
        print_opt("FLIS count", mh.flis_count);
        print_opt("unknown", mh.unknown10);
        print_opt("unknown", mh.unknown11);
        print_opt("SRCS index", mh.srcs_index);
        print_opt("SRCS count", mh.srcs_count);
        print_opt("unknown", mh.unknown12);
        print_opt("unknown", mh.unknown13);
        print_opt("extra record flags", mh.extra_flags.map(u32::from));
        print_opt("NCX offset", mh.ncx_index);
        print_opt("unknown", mh.unknown14);
        print_opt("unknown", mh.unknown15);
        print_opt("fragment index", mh.fragment_index);
        print_opt("skeleton index", mh.skeleton_index);
        print_opt("DATP index", mh.datp_index);
        print_opt("unknown", mh.unknown16);
        print_opt("guide index", mh.guide_index);
        print_opt("unknown", mh.unknown17);
        print_opt("unknown", mh.unknown18);
        print_opt("unknown", mh.unknown19);
        print_opt("unknown", mh.unknown20);
    }
}

fn print_records_meta(m: &MobiData) {
    for rec in &m.rec {
        println!("offset: {}", rec.offset);
        println!("size: {}", rec.data.len());
        println!("attributes: {}", rec.attributes);
        println!("uid: {}", rec.uid);
        println!();
    }
}

fn dump_records(m: &MobiData, fullpath: &Path, outdir: Option<&Path>) -> bool {
    let newdir = create_path(fullpath, outdir, "_records");
    if !make_directory(&newdir) {
        return false;
    }
    println!("Saving records to {}", newdir.display());
    for (i, rec) in m.rec.iter().enumerate() {
        let name = format!("record_{i}_uid_{}", rec.uid);
        if !write_to_dir(&newdir, &name, &rec.data) {
            return false;
        }
    }
    true
}

fn dump_rawml(m: &MobiData, fullpath: &Path, outdir: Option<&Path>) -> bool {
    let newpath = create_path(fullpath, outdir, ".rawml");
    println!("Saving rawml to {}", newpath.display());
    match m.get_rawml() {
        Ok(data) => write_file(&data, &newpath),
        Err(e) => {
            println!("Dumping rawml file failed ({})", libmobi_msg(&e));
            false
        }
    }
}

fn dump_cover(m: &MobiData, fullpath: &Path, outdir: Option<&Path>) -> bool {
    let record = m
        .get_exthrecord_by_tag(ExthTag::CoverOffset)
        .and_then(|exth| {
            let offset = decode_exthvalue(&exth.data) as usize;
            let first_resource = m.get_first_resource_record();
            let uid = first_resource.checked_add(offset)?;
            m.get_record_by_seqnumber(uid)
        });
    let Some(record) = record.filter(|r| r.data.len() >= 4) else {
        println!("Cover not found");
        return false;
    };
    let d = &record.data;
    let ext = if d.starts_with(b"\xff\xd8\xff") {
        "jpg"
    } else if d.starts_with(b"GIF8") {
        "gif"
    } else if d.len() >= 8 && d.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if d.len() >= 6 && d.starts_with(b"BM") {
        let bmp_size = u32::from_le_bytes([d[2], d[3], d[4], d[5]]) as usize;
        if d.len() == bmp_size { "bmp" } else { "raw" }
    } else {
        "raw"
    };
    let cover_path = create_path(fullpath, outdir, &format!("_cover.{ext}"));
    println!("Saving cover to {}", cover_path.display());
    write_file(d, &cover_path)
}

fn dump_rawml_parts(
    rawml: &MobiRawml,
    fullpath: &Path,
    outdir: Option<&Path>,
    epub_layout: bool,
) -> bool {
    let mut newdir = create_path(fullpath, outdir, "_markup");
    if !make_directory(&newdir) {
        return false;
    }
    println!("Saving markup to {}", newdir.display());
    if epub_layout {
        let meta_inf = newdir.join("META-INF");
        if !make_directory(&meta_inf) {
            return false;
        }
        if !write_to_dir(&meta_inf, "container.xml", EPUB_CONTAINER) {
            return false;
        }
        if !write_to_dir(&meta_inf, "mimetype", EPUB_MIMETYPE) {
            return false;
        }
        let oebps = newdir.join("OEBPS");
        if !make_directory(&oebps) {
            return false;
        }
        newdir = oebps;
    }
    for part in &rawml.markup {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("part{:05}.{}", part.uid, fm.extension);
        if !write_to_dir(&newdir, &name, &part.data) {
            return false;
        }
        println!("{name}");
    }
    for part in rawml.flow.iter().skip(1) {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("flow{:05}.{}", part.uid, fm.extension);
        if !write_to_dir(&newdir, &name, &part.data) {
            return false;
        }
        println!("{name}");
    }
    for part in &rawml.resources {
        if part.data.is_empty() {
            continue;
        }
        let fm = get_filemeta_by_type(part.file_type);
        let name = if epub_layout && fm.file_type == FileType::Opf {
            "content.opf".to_string()
        } else {
            format!("resource{:05}.{}", part.uid, fm.extension)
        };
        println!("{name}");
        if !write_to_dir(&newdir, &name, &part.data) {
            return false;
        }
    }
    true
}

/// Minimal pure-Rust ZIP writer (stored method 0, IEEE CRC-32) for EPUB packaging.
struct ZipWriter {
    buf: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            central: Vec::new(),
            count: 0,
        }
    }

    fn add_stored(&mut self, name: &str, data: &[u8]) -> bool {
        let Ok(name_len) = u16::try_from(name.len()) else {
            return false;
        };
        let Ok(data_len) = u32::try_from(data.len()) else {
            return false;
        };
        let Ok(local_offset) = u32::try_from(self.buf.len()) else {
            return false;
        };
        let Some(next_count) = self.count.checked_add(1) else {
            return false;
        };
        let crc = crc32(0, data);

        // Local file header
        self.buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        self.buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // flags
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // mod time
        self.buf.extend_from_slice(&0x0021u16.to_le_bytes()); // mod date
        self.buf.extend_from_slice(&crc.to_le_bytes());
        self.buf.extend_from_slice(&data_len.to_le_bytes()); // compressed size
        self.buf.extend_from_slice(&data_len.to_le_bytes()); // uncompressed size
        self.buf.extend_from_slice(&name_len.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // extra len
        self.buf.extend_from_slice(name.as_bytes());
        self.buf.extend_from_slice(data);

        // Central directory header
        self.central
            .extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        self.central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        self.central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        self.central.extend_from_slice(&0u16.to_le_bytes()); // flags
        self.central.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        self.central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        self.central.extend_from_slice(&0x0021u16.to_le_bytes()); // mod date
        self.central.extend_from_slice(&crc.to_le_bytes());
        self.central.extend_from_slice(&data_len.to_le_bytes());
        self.central.extend_from_slice(&data_len.to_le_bytes());
        self.central.extend_from_slice(&name_len.to_le_bytes());
        self.central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        self.central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        self.central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        self.central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        self.central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        self.central.extend_from_slice(&local_offset.to_le_bytes());
        self.central.extend_from_slice(name.as_bytes());

        self.count = next_count;
        true
    }

    fn finish(mut self) -> Option<Vec<u8>> {
        let cd_offset = u32::try_from(self.buf.len()).ok()?;
        let cd_size = u32::try_from(self.central.len()).ok()?;
        self.buf.extend_from_slice(&self.central);
        // End of central directory record
        self.buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // disk num
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
        self.buf.extend_from_slice(&self.count.to_le_bytes());
        self.buf.extend_from_slice(&self.count.to_le_bytes());
        self.buf.extend_from_slice(&cd_size.to_le_bytes());
        self.buf.extend_from_slice(&cd_offset.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // comment len
        Some(self.buf)
    }
}

fn create_epub(rawml: &MobiRawml, fullpath: &Path, outdir: Option<&Path>) -> bool {
    let zipfile = create_path(fullpath, outdir, ".epub");
    println!("Saving EPUB to {}", zipfile.display());
    let mut zip = ZipWriter::new();
    if !zip.add_stored("mimetype", EPUB_MIMETYPE) {
        println!("Could not add mimetype");
        return false;
    }
    if !zip.add_stored("META-INF/container.xml", EPUB_CONTAINER) {
        println!("Could not add container.xml");
        return false;
    }
    for part in &rawml.markup {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("OEBPS/part{:05}.{}", part.uid, fm.extension);
        if !zip.add_stored(&name, &part.data) {
            println!("Could not add file to archive: {name}");
            return false;
        }
    }
    for part in rawml.flow.iter().skip(1) {
        let fm = get_filemeta_by_type(part.file_type);
        let name = format!("OEBPS/flow{:05}.{}", part.uid, fm.extension);
        if !zip.add_stored(&name, &part.data) {
            println!("Could not add file to archive: {name}");
            return false;
        }
    }
    for part in &rawml.resources {
        if part.data.is_empty() {
            continue;
        }
        let fm = get_filemeta_by_type(part.file_type);
        let name = if fm.file_type == FileType::Opf {
            "OEBPS/content.opf".to_string()
        } else {
            format!("OEBPS/resource{:05}.{}", part.uid, fm.extension)
        };
        if !zip.add_stored(&name, &part.data) {
            println!("Could not add file to archive: {name}");
            return false;
        }
    }
    let Some(bytes) = zip.finish() else {
        println!("Could not finalize zip archive");
        return false;
    };
    write_file(&bytes, &zipfile)
}

fn dump_embedded_source(m: &MobiData, fullpath: &Path, outdir: Option<&Path>) -> bool {
    let data = match m.get_embedded_source() {
        Ok(Some(d)) if !d.is_empty() => d,
        Ok(_) => {
            println!("Source archive not found");
            return true;
        }
        Err(e) => {
            println!("Extracting source from mobi failed ({})", libmobi_msg(&e));
            return false;
        }
    };
    let newdir = create_path(fullpath, outdir, "_source");
    if !make_directory(&newdir) {
        return false;
    }
    let epub_magic = b"mimetypeapplication/epub+zip";
    let ext =
        if data.len() > 30 + epub_magic.len() && &data[30..30 + epub_magic.len()] == epub_magic {
            "epub"
        } else {
            "zip"
        };
    let (_, basename) = split_fullpath(fullpath);
    let srcsname = format!("{basename}_source.{ext}");
    if !write_to_dir(&newdir, &srcsname, data) {
        return false;
    }
    println!("Saving source archive to {srcsname}");

    let log = match m.get_embedded_log() {
        Ok(Some(d)) if !d.is_empty() => d,
        Ok(_) => {
            println!("Conversion log not found");
            return true;
        }
        Err(e) => {
            println!(
                "Extracting conversion log from mobi failed ({})",
                libmobi_msg(&e)
            );
            return false;
        }
    };
    let logname = format!("{basename}_source.txt");
    if !write_to_dir(&newdir, &logname, log) {
        return false;
    }
    println!("Saving conversion log to {logname}");
    true
}

fn split_hybrid(fullpath: &Path, outdir: Option<&Path>) -> bool {
    for use_kf8 in [false, true] {
        let mut m = match load_filename(fullpath) {
            Ok(m) => m,
            Err(e) => {
                println!("Error while loading document ({})", libmobi_msg(&e));
                return false;
            }
        };
        if let Err(e) = m.remove_hybrid_part(use_kf8) {
            println!("Error removing hybrid part ({})", libmobi_msg(&e));
            return false;
        }
        if !save_mobi(&mut m, fullpath, outdir, "split") {
            println!("Error saving file");
            return false;
        }
    }
    true
}

fn parse_args() -> Options {
    let args: Vec<String> = env::args().collect();
    let progname = args.first().map(String::as_str).unwrap_or("mobitool");
    if args.len() < 2 {
        print_usage(progname);
        process::exit(0);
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
                'c' => opts.dump_cover = true,
                'd' => opts.dump_rawml = true,
                'e' => opts.create_epub = true,
                'i' => opts.print_extended_meta = true,
                'm' => opts.print_rec_meta = true,
                'r' => opts.dump_rec = true,
                's' => opts.dump_parts = true,
                't' => opts.split = true,
                'u' => {}
                'x' => opts.extract_source = true,
                '7' => opts.parse_kf7 = true,
                'v' => {
                    println!("mobitool (oxymobi) {}", mobi::version());
                    process::exit(0);
                }
                'h' => {
                    print_usage(progname);
                    process::exit(0);
                }
                'o' | 'p' | 'P' => {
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
                        'o' => {
                            let p = PathBuf::from(&val);
                            if !dir_exists(&p) {
                                println!("Output directory is not valid");
                                process::exit(1);
                            }
                            opts.outdir = Some(p);
                        }
                        'p' => opts.pid = Some(val),
                        'P' => opts.serial = Some(val),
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
                    process::exit(0);
                }
            }
            j += 1;
        }
        i += 1;
    }

    if opts.filename.is_none() {
        println!("Missing filename");
        print_usage(progname);
        process::exit(0);
    }
    opts
}

fn main() {
    let mut opts = parse_args();
    let Some(fullpath) = opts.filename.as_ref() else {
        process::exit(1);
    };
    let outdir = opts.outdir.as_deref();

    let mut m = match load_filename(fullpath) {
        Ok(m) => m,
        Err(e) => {
            println!("Error while loading document ({})", libmobi_msg(&e));
            process::exit(1);
        }
    };

    if opts.parse_kf7 {
        m.parse_kf7();
        if m.is_hybrid() && m.is_kf8() {
            m.swap_mobidata();
        }
    }

    if opts.print_extended_meta {
        print_meta(&m);
    }

    if opts.create_epub && m.is_replica() {
        opts.create_epub = false;
        println!(
            "\nWarning: Can't create EPUB format from Print Replica book (ignoring -e argument)\n"
        );
    }

    if !opts.print_extended_meta {
        print_summary(&m);
    } else {
        print_exth(&m);
    }

    if (opts.pid.is_some() || opts.serial.is_some())
        && set_decryption_key(&mut m, opts.serial.as_deref(), opts.pid.as_deref()).is_err()
    {
        process::exit(1);
    }

    let mut ok = true;

    if opts.print_rec_meta {
        println!("\nPrinting records metadata...");
        print_records_meta(&m);
    }
    if opts.dump_rec {
        println!("\nDumping raw records...");
        ok = dump_records(&m, fullpath, outdir) && ok;
    }
    if opts.dump_rawml {
        println!("\nDumping rawml...");
        ok = dump_rawml(&m, fullpath, outdir) && ok;
    } else if opts.dump_parts || opts.create_epub {
        println!("\nReconstructing source resources...");
        match parse_rawml(&m) {
            Ok(rawml) => {
                if opts.create_epub && !opts.dump_parts {
                    println!("\nCreating EPUB...");
                    if !create_epub(&rawml, fullpath, outdir) {
                        println!("Creating EPUB failed");
                        ok = false;
                    }
                } else {
                    println!("\nDumping resources...");
                    if !dump_rawml_parts(&rawml, fullpath, outdir, opts.create_epub) {
                        println!("Dumping parts failed");
                        ok = false;
                    }
                }
            }
            Err(e) => {
                println!("Parsing rawml failed ({})", libmobi_msg(&e));
                ok = false;
            }
        }
    }
    if opts.extract_source {
        ok = dump_embedded_source(&m, fullpath, outdir) && ok;
    }
    if opts.dump_cover {
        ok = dump_cover(&m, fullpath, outdir) && ok;
    }
    if opts.split && !m.is_hybrid() {
        println!("File is not a hybrid, skip splitting");
        opts.split = false;
    }
    if opts.split {
        println!("\nSplitting hybrid file...");
        ok = split_hybrid(fullpath, outdir);
    }

    if !ok {
        process::exit(1);
    }
}
