//! Utility helpers, lookup tables, encoding conversions, and content decompression
//! ported from libmobi `util.c`.

use crate::buffer::{BufferRef, MobiBuffer};
use crate::compression::{decompress_huffman, decompress_lz77};
use crate::error::{MobiError, Result};
use crate::miniz::zlib_decompress;
use crate::read::{get_record_extrasize, parse_huffdic};
use crate::types::*;

const MOBI_FONT_OBFUSCATED_BUFFER_COUNT: usize = 52;

/// CP1252 (0x80..=0x9f) to UTF-8 byte sequences.
const CP1252_TO_UTF8: [[u8; 3]; 32] = [
    [0xe2, 0x82, 0xac], // 0x80 €
    [0, 0, 0],
    [0xe2, 0x80, 0x9a], // 0x82 ‚
    [0xc6, 0x92, 0],    // 0x83 ƒ
    [0xe2, 0x80, 0x9e], // 0x84 „
    [0xe2, 0x80, 0xa6], // 0x85 …
    [0xe2, 0x80, 0xa0], // 0x86 †
    [0xe2, 0x80, 0xa1], // 0x87 ‡
    [0xcb, 0x86, 0],    // 0x88 ˆ
    [0xe2, 0x80, 0xb0], // 0x89 ‰
    [0xc5, 0xa0, 0],    // 0x8a Š
    [0xe2, 0x80, 0xb9], // 0x8b ‹
    [0xc5, 0x92, 0],    // 0x8c Œ
    [0, 0, 0],
    [0xc5, 0xbd, 0], // 0x8e Ž
    [0, 0, 0],
    [0, 0, 0],
    [0xe2, 0x80, 0x98], // 0x91 ‘
    [0xe2, 0x80, 0x99], // 0x92 ’
    [0xe2, 0x80, 0x9c], // 0x93 “
    [0xe2, 0x80, 0x9d], // 0x94 ”
    [0xe2, 0x80, 0xa2], // 0x95 •
    [0xe2, 0x80, 0x93], // 0x96 –
    [0xe2, 0x80, 0x94], // 0x97 —
    [0xcb, 0x9c, 0],    // 0x98 ˜
    [0xe2, 0x84, 0xa2], // 0x99 ™
    [0xc5, 0xa1, 0],    // 0x9a š
    [0xe2, 0x80, 0xba], // 0x9b ›
    [0xc5, 0x93, 0],    // 0x9c œ
    [0, 0, 0],
    [0xc5, 0xbe, 0], // 0x9e ž
    [0xc5, 0xb8, 0], // 0x9f Ÿ
];

/// Convert Unicode codepoint to UTF-8 bytes (matching libmobi's `mobi_unicode_to_utf8`).
pub fn unicode_to_utf8(codepoint: u32) -> Option<Vec<u8>> {
    let ch = char::from_u32(codepoint)?;
    let mut buf = [0u8; 4];
    Some(ch.encode_utf8(&mut buf).as_bytes().to_vec())
}

/// Convert CP1252-encoded bytes to UTF-8 (stops at first NUL byte, matching libmobi).
pub fn cp1252_to_utf8(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() + input.len() / 2);
    for &b in input {
        if b == 0 {
            break;
        }
        if b < 0x80 {
            out.push(b);
        } else if b < 0xa0 {
            let entry = CP1252_TO_UTF8[(b - 0x80) as usize];
            if entry[0] == 0 {
                // Match libmobi replacement bytes
                out.push(0xef);
                out.push(0xbf);
                out.push(0xbd);
            } else {
                for &c in &entry {
                    if c == 0 {
                        break;
                    }
                    out.push(c);
                }
            }
        } else if b < 0xc0 {
            out.push(0xc2);
            out.push(b);
        } else {
            out.push(0xc3);
            out.push((b & 0x3f) + 0x80);
        }
    }
    out
}

/// Convert CP1252 bytes to UTF-8 matching libmobi's exact byte behavior (including `0xff 0xfd` for unmapped).
pub fn cp1252_to_utf8_exact(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() + input.len() / 2);
    for &b in input {
        if b == 0 {
            break;
        }
        if b < 0x80 {
            out.push(b);
        } else if b < 0xa0 {
            let entry = CP1252_TO_UTF8[(b - 0x80) as usize];
            if entry[0] == 0 {
                out.push(0xff);
                out.push(0xfd);
            } else {
                for &c in &entry {
                    if c == 0 {
                        break;
                    }
                    out.push(c);
                }
            }
        } else if b < 0xc0 {
            out.push(0xc2);
            out.push(b);
        } else {
            out.push(0xc3);
            out.push((b & 0x3f) + 0x80);
        }
    }
    out
}

/// Convert UTF-8 bytes to CP1252 (stops at NUL; unmappable chars become `?`).
pub fn utf8_to_cp1252(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() && input[i] != 0 {
        let b0 = input[i];
        if b0 < 0x80 {
            out.push(b0);
            i += 1;
        } else if (b0 & 0xe0) == 0xc0 {
            if i + 1 >= input.len() {
                break;
            }
            let b1 = input[i + 1];
            let mapped = if b0 == 0xc2 && (0xa0..=0xbf).contains(&b1) {
                b1
            } else if b0 == 0xc3 && (0x80..=0xbf).contains(&b1) {
                b1 + 0x40
            } else if b0 == 0xc5 {
                match b1 {
                    0xa0 => 0x8a,
                    0x92 => 0x8c,
                    0xbd => 0x8e,
                    0xa1 => 0x9a,
                    0x93 => 0x9c,
                    0xbe => 0x9e,
                    0xb8 => 0x9f,
                    _ => b'?',
                }
            } else if b0 == 0xc6 && b1 == 0x92 {
                0x83
            } else if b0 == 0xcb && b1 == 0x86 {
                0x88
            } else {
                b'?'
            };
            out.push(mapped);
            i += 2;
        } else if (b0 & 0xf0) == 0xe0 {
            if i + 2 >= input.len() {
                break;
            }
            let b1 = input[i + 1];
            let b2 = input[i + 2];
            let mapped = if b0 == 0xe2 && b1 == 0x80 {
                match b2 {
                    0x9a => 0x82,
                    0x9e => 0x84,
                    0xa6 => 0x85,
                    0xa0 => 0x86,
                    0xb0 => 0x89,
                    0xb9 => 0x8b,
                    0x98 => 0x91,
                    0x99 => 0x92,
                    0x9c => 0x93,
                    0x9d => 0x94,
                    0xa2 => 0x95,
                    0x93 => 0x96,
                    0x94 => 0x97,
                    0xba => 0x9b,
                    _ => b'?',
                }
            } else if b0 == 0xe2 && b1 == 0x82 && b2 == 0xac {
                0x80
            } else if b0 == 0xe2 && b1 == 0x84 && b2 == 0xa2 {
                0x99
            } else {
                b'?'
            };
            out.push(mapped);
            i += 3;
        } else if (b0 & 0xf8) == 0xf0 {
            if i + 3 >= input.len() {
                break;
            }
            out.push(b'?');
            i += 4;
        } else {
            out.push(b'?');
            i += 1;
        }
    }
    out
}

/// Decode Latin ligature sequence in INDX to CP1252.
pub fn ligature_to_cp1252(byte1: u8, byte2: u8) -> u8 {
    match (byte1, byte2) {
        (1, 0x45) => 0x8c, // OE
        (2, 0x65) => 0x9c, // oe
        (3, 0x45) => 0xc6, // AE
        (4, 0x65) => 0xe6, // ae
        (5, 0x73) => 0xdf, // ss
        _ => 0,
    }
}

/// Decode Latin ligature sequence in INDX to UTF-16 code unit.
pub fn ligature_to_utf16(byte1: u32, byte2: u32) -> u16 {
    match (byte1, byte2) {
        (1, 0x45) => 0x152,
        (2, 0x65) => 0x153,
        (3, 0x45) => 0xc6,
        (4, 0x65) => 0xe6,
        (5, 0x73) => 0xdf,
        _ => 0xfffd,
    }
}

/// Mobipocket language-region table matching libmobi `mobi_locale`.
fn locale_table() -> &'static [(u8, &'static [&'static str])] {
    &[
        (0, &["neutral"]),
        (
            1,
            &[
                "ar", "ar-sa", "ar", "ar-eg", "ar", "ar-dz", "ar-ma", "ar-tn", "ar-om", "ar-ye",
                "ar-sy", "ar-jo", "ar-lb", "ar-kw", "ar-ae", "ar-bh", "ar-qa",
            ],
        ),
        (2, &["bg"]),
        (3, &["ca"]),
        (4, &["zh", "zh-tw", "zh-cn", "zh-hk", "zh-sg"]),
        (5, &["cs"]),
        (6, &["da"]),
        (7, &["de", "de-de", "de-ch", "de-at", "de-lu", "de-li"]),
        (8, &["el"]),
        (
            9,
            &[
                "en", "en-us", "en-gb", "en-au", "en-ca", "en-nz", "en-ie", "en-za", "en-jm", "en",
                "en-bz", "en-tt", "en-zw", "en-ph",
            ],
        ),
        (
            10,
            &[
                "es", "es-es", "es-mx", "es", "es-gt", "es-cr", "es-pa", "es-do", "es-ve", "es-co",
                "es-pe", "es-ar", "es-ec", "es-cl", "es-uy", "es-py", "es-bo", "es-sv", "es-hn",
                "es-ni", "es-pr",
            ],
        ),
        (11, &["fi"]),
        (
            12,
            &["fr", "fr-fr", "fr-be", "fr-ca", "fr-ch", "fr-lu", "fr-mc"],
        ),
        (13, &["he"]),
        (14, &["hu"]),
        (15, &["is"]),
        (16, &["it", "it-it", "it-ch"]),
        (17, &["ja"]),
        (18, &["ko"]),
        (19, &["nl", "nl-nl", "nl-be"]),
        (20, &["no"]),
        (21, &["pl"]),
        (22, &["pt", "pt-br", "pt-pt"]),
        (23, &["rm"]),
        (24, &["ro"]),
        (25, &["ru"]),
        (26, &["hr", "sr", "sr", "sr", "sr"]),
        (27, &["sk"]),
        (28, &["sq"]),
        (29, &["sv", "sv-se", "sv-fi"]),
        (30, &["th"]),
        (31, &["tr"]),
        (32, &["ur"]),
        (33, &["id"]),
        (34, &["uk"]),
        (35, &["be"]),
        (36, &["sl"]),
        (37, &["et"]),
        (38, &["lv"]),
        (39, &["lt"]),
        (41, &["fa"]),
        (42, &["vi"]),
        (43, &["hy"]),
        (44, &["az"]),
        (45, &["eu"]),
        (46, &["sb"]),
        (47, &["mk"]),
        (48, &["sx"]),
        (49, &["ts"]),
        (50, &["tn"]),
        (52, &["xh"]),
        (53, &["zu"]),
        (54, &["af"]),
        (55, &["ka"]),
        (56, &["fo"]),
        (57, &["hi"]),
        (58, &["mt"]),
        (59, &["sz"]),
        (60, &["ga"]),
        (62, &["ms"]),
        (63, &["kk"]),
        (65, &["sw"]),
        (67, &["uz", "uz", "uz-uz"]),
        (68, &["tt"]),
        (69, &["bn"]),
        (70, &["pa"]),
        (71, &["gu"]),
        (72, &["or"]),
        (73, &["ta"]),
        (74, &["te"]),
        (75, &["kn"]),
        (76, &["ml"]),
        (77, &["as"]),
        (78, &["mr"]),
        (79, &["sa"]),
        (82, &["cy", "cy-gb"]),
        (83, &["gl", "gl-es"]),
        (87, &["x-kok"]),
        (97, &["ne"]),
        (98, &["fy"]),
    ]
}

/// Convert a Mobipocket locale number to a locale tag string.
pub fn get_locale_string(locale_number: u32) -> Option<&'static str> {
    let lang_code = (locale_number & 0xff) as u8;
    let region_code = ((locale_number >> 8) / 4) as usize;
    for &(code, regions) in locale_table() {
        if code == lang_code {
            return regions.get(region_code).copied();
        }
    }
    None
}

/// Convert a locale tag string (e.g. "en-us") to a Mobipocket locale number.
pub fn get_locale_number(locale_string: &str) -> usize {
    if locale_string.len() < 2 {
        return 0;
    }
    let lower = locale_string.to_ascii_lowercase();
    let Some(prefix) = lower.get(..2) else {
        return 0;
    };
    for &(code, regions) in locale_table() {
        if regions[0].starts_with(prefix) {
            for (region_idx, &tag) in regions.iter().enumerate() {
                if tag == lower {
                    return ((region_idx * 4) << 8) | usize::from(code);
                }
            }
            return usize::from(code);
        }
    }
    0
}

/// File type metadata table.
pub fn get_filemeta_by_type(file_type: FileType) -> FileMeta {
    match file_type {
        FileType::Html => FileMeta {
            file_type,
            extension: "html",
            mime_type: "application/xhtml+xml",
        },
        FileType::Css => FileMeta {
            file_type,
            extension: "css",
            mime_type: "text/css",
        },
        FileType::Svg => FileMeta {
            file_type,
            extension: "svg",
            mime_type: "image/svg+xml",
        },
        FileType::Jpg => FileMeta {
            file_type,
            extension: "jpg",
            mime_type: "image/jpeg",
        },
        FileType::Gif => FileMeta {
            file_type,
            extension: "gif",
            mime_type: "image/gif",
        },
        FileType::Png => FileMeta {
            file_type,
            extension: "png",
            mime_type: "image/png",
        },
        FileType::Bmp => FileMeta {
            file_type,
            extension: "bmp",
            mime_type: "image/bmp",
        },
        FileType::Otf => FileMeta {
            file_type,
            extension: "otf",
            mime_type: "application/vnd.ms-opentype",
        },
        FileType::Ttf => FileMeta {
            file_type,
            extension: "ttf",
            mime_type: "application/x-font-truetype",
        },
        FileType::Mp3 => FileMeta {
            file_type,
            extension: "mp3",
            mime_type: "audio/mpeg",
        },
        FileType::Mpg => FileMeta {
            file_type,
            extension: "mpg",
            mime_type: "video/mpeg",
        },
        FileType::Pdf => FileMeta {
            file_type,
            extension: "pdf",
            mime_type: "application/pdf",
        },
        FileType::Opf => FileMeta {
            file_type,
            extension: "opf",
            mime_type: "application/oebps-package+xml",
        },
        FileType::Ncx => FileMeta {
            file_type,
            extension: "ncx",
            mime_type: "application/x-dtbncx+xml",
        },
        _ => FileMeta {
            file_type: FileType::Unknown,
            extension: "dat",
            mime_type: "application/unknown",
        },
    }
}

/// EXTH tag metadata table.
pub fn get_exthtagmeta_by_tag(tag: ExthTag) -> ExthMeta {
    use ExthTag::*;
    use ExthType::*;
    let (exth_type, name) = match tag {
        Sample => (Numeric, "Sample"),
        StartReading => (Numeric, "Start offset"),
        Kf8Boundary => (Numeric, "K8 boundary offset"),
        CountResources => (Numeric, "K8 count of resources, fonts, images"),
        RescOffset => (Numeric, "RESC offset"),
        CoverOffset => (Numeric, "Cover offset"),
        ThumbOffset => (Numeric, "Thumbnail offset"),
        HasFakeCover => (Numeric, "Has fake cover"),
        CreatorSoft => (Numeric, "Creator software"),
        CreatorMajor => (Numeric, "Creator major version"),
        CreatorMinor => (Numeric, "Creator minor version"),
        CreatorBuild => (Numeric, "Creator build number"),
        ClippingLimit => (Numeric, "Clipping limit"),
        PublisherLimit => (Numeric, "Publisher limit"),
        TtsDisable => (Numeric, "Text to speech disabled"),
        ReadForFree => (Numeric, "Read for Free"),
        DrmServer => (String, "Drm server id"),
        DrmCommerce => (String, "Drm commerce id"),
        DrmEbookBase => (String, "Drm Ebookbase book id"),
        Title => (String, "Title"),
        Author => (String, "Creator"),
        Publisher => (String, "Publisher"),
        Imprint => (String, "Imprint"),
        Description => (String, "Description"),
        Isbn => (String, "ISBN"),
        Subject => (String, "Subject"),
        PublishingDate => (String, "Published"),
        Review => (String, "Review"),
        Contributor => (String, "Contributor"),
        Rights => (String, "Rights"),
        SubjectCode => (String, "Subject code"),
        Type => (String, "Type"),
        Source => (String, "Source"),
        Asin => (String, "ASIN"),
        Version => (String, "Version number"),
        Adult => (String, "Adult"),
        Price => (String, "Price"),
        Currency => (String, "Currency"),
        FixedLayout => (String, "Fixed layout"),
        BookType => (String, "Book type"),
        OrientationLock => (String, "Orientation lock"),
        OrigResolution => (String, "Original resolution"),
        ZeroGutter => (String, "Zero gutter"),
        ZeroMargin => (String, "Zero margin"),
        Kf8CoverUri => (String, "K8 masthead/cover image"),
        RegionMagni => (String, "Region magnification"),
        DictName => (String, "Dictionary short name"),
        Watermark => (String, "Watermark"),
        DocType => (String, "Document type"),
        LastUpdate => (String, "Last update time"),
        UpdatedTitle => (String, "Updated title"),
        Asin504 => (String, "ASIN (504)"),
        TitleFileAs => (String, "Title file as"),
        CreatorFileAs => (String, "Creator file as"),
        PublisherFileAs => (String, "Publisher file as"),
        Language => (String, "Language"),
        Alignment => (String, "Primary writing mode"),
        PageDir => (String, "Page progression direction"),
        OverrideFonts => (String, "Override kindle fonts"),
        SourceDesc => (String, "Original source description"),
        DictLangIn => (String, "Dictionary input language"),
        DictLangOut => (String, "Dictionary output language"),
        InputSource => (String, "Input source type"),
        CreatorBuildRev => (String, "Creator build revision"),
        CreatorString => (String, "Creator software string"),
        TamperKeys => (Binary, "Tamper proof keys"),
        FontSignature => (Binary, "Font signature"),
        Rental => (Binary, "Rental indicator"),
        Unk403 => (Binary, "Unknown (403)"),
        Unk407 => (Binary, "Unknown (407)"),
        Unk450 => (Binary, "Unknown (450)"),
        Unk451 => (Binary, "Unknown (451)"),
        Unk452 => (Binary, "Unknown (452)"),
        Unk453 => (Binary, "Unknown (453)"),
    };
    ExthMeta {
        tag: Some(tag),
        exth_type,
        name,
    }
}

/// Decode a big-endian numeric EXTH value (up to 4 bytes).
pub fn decode_exthvalue(data: &[u8]) -> u32 {
    let mut val = 0u32;
    let n = data.len().min(4);
    for &b in &data[..n] {
        val = (val << 8) | u32::from(b);
    }
    val
}

const HTML_ENTITIES: &[(&str, &str)] = &[
    ("&quot;", "\""),
    ("&amp;", "&"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&apos;", "'"),
    ("&nbsp;", "\u{00a0}"),
    ("&copy;", "\u{00a9}"),
    ("&reg;", "\u{00ae}"),
    ("&cent;", "\u{00a2}"),
    ("&pound;", "\u{00a3}"),
    ("&sect;", "\u{00a7}"),
    ("&laquo;", "\u{00ab}"),
    ("&raquo;", "\u{00bb}"),
    ("&deg;", "\u{00b0}"),
    ("&plusmn;", "\u{00b1}"),
    ("&middot;", "\u{00b7}"),
    ("&frac12;", "\u{00bd}"),
    ("&ndash;", "\u{2013}"),
    ("&mdash;", "\u{2014}"),
    ("&lsquo;", "\u{2018}"),
    ("&sbquo;", "\u{201a}"),
    ("&ldquo;", "\u{201c}"),
    ("&rdquo;", "\u{201d}"),
    ("&bdquo;", "\u{201e}"),
    ("&dagger;", "\u{2020}"),
    ("&Dagger;", "\u{2021}"),
    ("&bull;", "\u{2022}"),
    ("&hellip;", "\u{2026}"),
    ("&prime;", "\u{2032}"),
    ("&Prime;", "\u{2033}"),
    ("&euro;", "\u{20ac}"),
    ("&trade;", "\u{2122}"),
];

/// Decode basic HTML entities in a UTF-8 string.
pub fn decode_htmlentities(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let rest = &input[i..];
            if let Some(after) = rest
                .strip_prefix("&#x")
                .or_else(|| rest.strip_prefix("&#X"))
            {
                if let Some(semi) = after.find(';')
                    && let Ok(cp) = u32::from_str_radix(&after[..semi], 16)
                    && let Some(ch) = char::from_u32(cp)
                {
                    out.push(ch);
                    i += 3 + semi + 1;
                    continue;
                }
            } else if let Some(after) = rest.strip_prefix("&#") {
                if let Some(semi) = after.find(';')
                    && let Ok(cp) = after[..semi].parse::<u32>()
                    && let Some(ch) = char::from_u32(cp)
                {
                    out.push(ch);
                    i += 2 + semi + 1;
                    continue;
                }
            } else {
                let mut matched = false;
                for &(name, rep) in HTML_ENTITIES {
                    if rest.starts_with(name) {
                        out.push_str(rep);
                        i += name.len();
                        matched = true;
                        break;
                    }
                }
                if matched {
                    continue;
                }
            }
        }
        let Some(ch) = input[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Convert a PDB header timestamp (Mac epoch or Unix epoch, BE or LE quirk) to Unix timestamp.
pub fn pdbtime_to_unix(pdb_time: u32) -> i64 {
    let mut t = pdb_time;
    const UNIX_1996: u32 = 820_454_400;
    if t < UNIX_1996 && t > 0 {
        t = t.swap_bytes();
    }
    const MAC_FLAG: u32 = 1u32 << 31;
    let mut out = i64::from(t);
    if (t & MAC_FLAG) != 0 {
        out -= EPOCH_MAC_DIFF as i64;
    }
    out
}

/// Decode base-32 uppercase FID (`0-9`, `A-V`, max 6 chars) to `u32`.
pub fn base32_decode(decoded: &mut u32, encoded: &str) -> Result<()> {
    let trimmed = encoded.trim_start_matches('0');
    if trimmed.len() > 6 {
        return Err(MobiError::ParamErr);
    }
    let mut val = 0u32;
    for b in trimmed.bytes() {
        let digit = match b {
            b'0'..=b'9' => u32::from(b - b'0'),
            b'A'..=b'V' => u32::from(b - b'A' + 10),
            _ => return Err(MobiError::corrupt("Illegal base32 character")),
        };
        val = val * 32 + digit;
    }
    *decoded = val;
    Ok(())
}

/// Encode a `u32` as a 4-character uppercase base-32 FID.
pub fn base32_encode(mut val: u32) -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
    let mut buf = [b'0'; 4];
    for i in (0..4).rev() {
        buf[i] = ALPHABET[(val & 0x1f) as usize];
        val >>= 5;
    }
    String::from_utf8(buf.to_vec()).unwrap_or_default()
}

/// Remove NUL bytes in-place (for older MOBI v1-v3 uncompressed text records).
pub fn remove_zeros(buf: &mut Vec<u8>) {
    buf.retain(|&b| b != 0);
}

/// Get bit count (popcount) of a byte.
pub fn bitcount(byte: u8) -> u32 {
    byte.count_ones()
}

pub fn get32be(buf: &[u8]) -> u32 {
    u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]])
}

pub fn get32le(buf: &[u8]) -> u32 {
    u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
}

/// Standard IEEE 802.3 CRC-32 (matches zlib `crc32`).
pub fn crc32(init: u32, data: &[u8]) -> u32 {
    let mut crc = !init;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Determine resource file type by magic header.
pub fn determine_resource_type(data: &[u8]) -> FileType {
    if data.len() < 4 {
        return FileType::Unknown;
    }
    if data.starts_with(b"\xff\xd8\xff") {
        return FileType::Jpg;
    }
    if data.starts_with(b"GIF8") {
        return FileType::Gif;
    }
    if data.len() >= 8 && data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return FileType::Png;
    }
    if data.starts_with(FONT_MAGIC) {
        return FileType::Font;
    }
    if data.len() >= 8 && data.starts_with(BOUNDARY_MAGIC) {
        return FileType::Break;
    }
    if data.starts_with(EOF_MAGIC) {
        return FileType::Break;
    }
    if data.len() >= 6 && data.starts_with(b"BM") {
        let bmp_size = get32le(&data[2..6]) as usize;
        if data.len() == bmp_size {
            return FileType::Bmp;
        }
    } else if data.starts_with(AUDI_MAGIC) {
        return FileType::Audio;
    } else if data.starts_with(VIDE_MAGIC) {
        return FileType::Video;
    }
    FileType::Unknown
}

/// Determine font type (OTF/TTF) by magic bytes.
pub fn determine_font_type(data: &[u8]) -> FileType {
    if data.len() >= 4 {
        if &data[..4] == b"OTTO" {
            return FileType::Otf;
        }
        if &data[..4] == b"\x00\x01\x00\x00" || &data[..4] == b"true" {
            return FileType::Ttf;
        }
    }
    FileType::Unknown
}

/// Decode a FONT resource record (de-XOR obfuscation + optional zlib decompression).
pub fn decode_font_resource(data: &[u8]) -> Result<(Vec<u8>, FileType)> {
    if data.len() < FONT_HEADER_LEN {
        return Err(MobiError::corrupt("Font resource record too short"));
    }
    let mut work = data.to_vec();
    let mut buf = BufferRef::new(&work);
    if !buf.match_magic(FONT_MAGIC) {
        return Err(MobiError::corrupt("Wrong magic for font resource"));
    }
    buf.seek(4)?;
    let decoded_size = buf.get32()? as usize;
    if decoded_size == 0 || decoded_size > FONT_SIZEMAX {
        return Err(MobiError::corrupt("Invalid declared font resource size"));
    }
    let flags = buf.get32()?;
    let data_offset = buf.get32()? as usize;
    let xor_key_len = buf.get32()? as usize;
    let xor_key_offset = buf.get32()? as usize;

    let zlib_flag = 1u32;
    let xor_flag = 2u32;
    if data_offset > work.len() {
        return Err(MobiError::corrupt("Invalid font data offset"));
    }
    if (flags & xor_flag) != 0 && xor_key_len > 0 {
        if xor_key_len > work.len() || xor_key_offset > work.len() - xor_key_len {
            return Err(MobiError::corrupt("Invalid obfuscated font key offsets"));
        }
        let xor_key = work[xor_key_offset..xor_key_offset + xor_key_len].to_vec();
        let xor_limit = xor_key_len.saturating_mul(MOBI_FONT_OBFUSCATED_BUFFER_COUNT);
        let mut i = 0usize;
        let mut pos = data_offset;
        while pos < work.len() && i < xor_limit {
            work[pos] ^= xor_key[i % xor_key_len];
            pos += 1;
            i += 1;
        }
    }
    let encoded = &work[data_offset..];
    let decoded = if (flags & zlib_flag) != 0 {
        let out = zlib_decompress(encoded, decoded_size)?;
        if out.len() != decoded_size {
            return Err(MobiError::corrupt(format!(
                "Decompressed font size ({}) differs from declared ({decoded_size})",
                out.len()
            )));
        }
        out
    } else {
        if decoded_size < encoded.len() {
            return Err(MobiError::corrupt("Font size larger than declared"));
        }
        encoded.to_vec()
    };
    let mut ftype = determine_font_type(&decoded);
    if ftype == FileType::Unknown {
        ftype = FileType::Ttf;
    }
    Ok((decoded, ftype))
}

/// Decode an AUDI resource record.
pub fn decode_audio_resource(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < MEDIA_HEADER_LEN {
        return Err(MobiError::corrupt("Audio resource record too short"));
    }
    let mut buf = BufferRef::new(data);
    if !buf.match_magic(AUDI_MAGIC) {
        return Err(MobiError::corrupt("Wrong magic for audio resource"));
    }
    buf.seek(4)?;
    let offset = buf.get32()? as usize;
    buf.set_pos(offset)?;
    Ok(data[offset..].to_vec())
}

/// Decode a VIDE resource record.
pub fn decode_video_resource(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < MEDIA_HEADER_LEN {
        return Err(MobiError::corrupt("Video resource record too short"));
    }
    let mut buf = BufferRef::new(data);
    if !buf.match_magic(VIDE_MAGIC) {
        return Err(MobiError::corrupt("Wrong magic for video resource"));
    }
    buf.seek(4)?;
    let offset = buf.get32()? as usize;
    buf.set_pos(offset)?;
    Ok(data[offset..].to_vec())
}

/// Determine flow part type (`T_CSS`, `T_SVG`, or `T_UNKNOWN`) by searching part 0 for `kindle:flow:...`.
pub fn determine_flowpart_type(rawml: &MobiRawml, part_number: usize) -> FileType {
    if part_number == 0 || !rawml.is_kf8() {
        return FileType::Html;
    }
    if part_number > 9999 {
        return FileType::Unknown;
    }
    let Some(part0) = rawml.flow.first() else {
        return FileType::Unknown;
    };
    let target = format!("\"kindle:flow:{part_number:04}?mime=");
    if let Some(val) = crate::parse_rawml::find_attrvalue(&part0.data, FileType::Html, &target) {
        let s = String::from_utf8_lossy(&val.value);
        if s.contains("text/css") {
            return FileType::Css;
        }
        if s.contains("image/svg+xml") {
            return FileType::Svg;
        }
    }
    FileType::Unknown
}

impl MobiData {
    pub fn get_encoding(&self) -> Encoding {
        if let Some(Encoding::Utf8) = self.mh.as_ref().and_then(|mh| mh.text_encoding) {
            Encoding::Utf8
        } else {
            Encoding::Cp1252
        }
    }

    pub fn is_cp1252(&self) -> bool {
        self.get_encoding() == Encoding::Cp1252
    }

    pub fn exists_mobiheader(&self) -> bool {
        self.mh.is_some()
    }

    pub fn exists_fdst(&self) -> bool {
        if self.get_fileversion() <= 3 {
            return false;
        }
        let Some(mh) = self.mh.as_ref() else {
            return false;
        };
        if self.get_fileversion() >= 8 {
            matches!(mh.fdst_index, Some(idx) if idx != MOBI_NOTSET)
        } else {
            mh.fdst_section_count.unwrap_or(0) > 1
                && matches!(mh.last_text_index, Some(idx) if idx != u16::MAX)
        }
    }

    pub fn get_fdst_record_number(&self) -> usize {
        let Some(mh) = self.mh.as_ref() else {
            return MOBI_NOTSET as usize;
        };
        let offset = self.get_kf8offset();
        if let Some(fdst_idx) = mh.fdst_index
            && fdst_idx != MOBI_NOTSET
            && mh.fdst_section_count.unwrap_or(0) > 1
        {
            return fdst_idx as usize + offset;
        }
        if mh.fdst_section_count.unwrap_or(0) > 1
            && let Some(last) = mh.last_text_index
        {
            return usize::from(last);
        }
        MOBI_NOTSET as usize
    }

    pub fn exists_skel_indx(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.skeleton_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn exists_frag_indx(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.fragment_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn exists_guide_indx(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.guide_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn exists_ncx(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.ncx_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn exists_orth(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.orth_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn exists_infl(&self) -> bool {
        matches!(self.mh.as_ref().and_then(|m| m.infl_index), Some(v) if v != MOBI_NOTSET)
    }

    pub fn is_hybrid(&self) -> bool {
        self.kf8_boundary_offset != MOBI_NOTSET
    }

    pub fn is_mobipocket(&self) -> bool {
        self.ph
            .as_ref()
            .map(|p| &p.db_type == b"BOOK" && &p.creator == b"MOBI")
            .unwrap_or(false)
    }

    pub fn is_textread(&self) -> bool {
        self.ph
            .as_ref()
            .map(|p| &p.db_type == b"TEXt" && &p.creator == b"REAd")
            .unwrap_or(false)
    }

    pub fn is_dictionary(&self) -> bool {
        self.get_fileversion() < 8 && self.exists_orth()
    }

    pub fn is_encrypted(&self) -> bool {
        if !(self.is_mobipocket() || self.is_textread()) {
            return false;
        }
        matches!(
            self.rh.as_ref().map(|r| r.encryption_type),
            Some(MOBI_ENCRYPTION_V1 | MOBI_ENCRYPTION_V2)
        )
    }

    pub fn has_drmkey(&self) -> bool {
        self.drm.key.is_some()
    }

    pub fn has_drmcookies(&self) -> bool {
        !self.drm.cookies.is_empty()
    }

    pub fn is_replica(&self) -> bool {
        if self.rh.as_ref().map(|r| r.compression_type) == Some(MOBI_COMPRESSION_NONE)
            && let Some(rec) = self.rec.get(1)
        {
            return rec.data.len() >= 5 && rec.data.starts_with(REPLICA_MAGIC);
        }
        false
    }

    pub fn get_fileversion(&self) -> usize {
        let Some(ph) = self.ph.as_ref() else {
            return MOBI_NOTSET as usize;
        };
        let mut version = 1usize;
        if &ph.db_type == b"BOOK"
            && &ph.creator == b"MOBI"
            && let Some(mh) = self.mh.as_ref()
            && let Some(header_length) = mh.header_length
        {
            if header_length < MOBI_HEADER_V2_SIZE {
                version = 2;
            } else if let Some(v) = mh.version
                && v > 1
            {
                if (v > 2 && header_length < MOBI_HEADER_V3_SIZE)
                    || (v > 3 && header_length < MOBI_HEADER_V4_SIZE)
                    || (v > 5 && header_length < MOBI_HEADER_V5_SIZE)
                {
                    return MOBI_NOTSET as usize;
                }
                version = v as usize;
            }
        }
        version
    }

    pub fn is_kf8(&self) -> bool {
        let v = self.get_fileversion();
        v != MOBI_NOTSET as usize && v >= 8
    }

    pub fn get_textrecord_maxsize(&self) -> u16 {
        let mut max_record_size = RECORD0_TEXT_SIZE_MAX as u16;
        if let Some(rh) = self.rh.as_ref() {
            if rh.text_record_size > max_record_size {
                max_record_size = rh.text_record_size;
            }
            if self.exists_mobiheader() && self.get_fileversion() <= 3 {
                let text_length = usize::from(max_record_size) * usize::from(rh.text_record_count);
                if text_length <= RAWTEXT_SIZEMAX && (rh.text_length as usize) > text_length {
                    max_record_size = (RECORD0_TEXT_SIZE_MAX * 2) as u16;
                }
            }
        }
        max_record_size
    }

    pub fn get_text_maxsize(&self) -> Option<usize> {
        let rh = self.rh.as_ref()?;
        if rh.text_record_count == 0 {
            return None;
        }
        let max_rec = usize::from(self.get_textrecord_maxsize());
        let mut maxsize = usize::from(rh.text_record_count) * max_rec;
        if self.exists_mobiheader()
            && self.get_fileversion() <= 3
            && (rh.text_length as usize) > maxsize
        {
            maxsize = rh.text_length as usize;
        }
        if maxsize > RAWTEXT_SIZEMAX {
            return None;
        }
        Some(maxsize)
    }

    pub fn get_first_resource_record(&self) -> usize {
        if self.is_hybrid()
            && self.use_kf8
            && let Some(idx) = self
                .next
                .as_ref()
                .and_then(|n| n.mh.as_ref())
                .and_then(|m| m.image_index)
        {
            return idx as usize;
        }
        if let Some(idx) = self.mh.as_ref().and_then(|m| m.image_index) {
            return idx as usize;
        }
        MOBI_NOTSET as usize
    }

    pub fn get_kf8offset(&self) -> usize {
        if self.use_kf8 && self.kf8_boundary_offset != MOBI_NOTSET {
            self.kf8_boundary_offset as usize + 1
        } else {
            0
        }
    }

    pub fn get_kf8boundary_seqnumber(&self) -> usize {
        if let Some(exth) = self.get_exthrecord_by_tag(ExthTag::Kf8Boundary) {
            let rec_num = decode_exthvalue(&exth.data);
            if rec_num > 0 {
                let idx = (rec_num - 1) as usize;
                if let Some(rec) = self.get_record_by_seqnumber(idx)
                    && rec.data.len() >= BOUNDARY_MAGIC.len()
                    && rec.data.starts_with(BOUNDARY_MAGIC)
                {
                    return idx;
                }
            }
        }
        MOBI_NOTSET as usize
    }

    pub fn get_record_by_uid(&self, uid: u32) -> Option<&PdbRecord> {
        self.rec.iter().find(|r| r.uid == uid)
    }

    pub fn get_record_by_seqnumber(&self, num: usize) -> Option<&PdbRecord> {
        self.rec.get(num)
    }

    pub fn get_record_by_seqnumber_mut(&mut self, num: usize) -> Option<&mut PdbRecord> {
        self.rec.get_mut(num)
    }

    pub fn get_exthrecord_by_tag(&self, tag: ExthTag) -> Option<&ExthHeader> {
        self.eh.iter().find(|e| e.tag == tag as u32)
    }

    pub fn get_exthrecord_by_tag_u32(&self, tag: u32) -> Option<&ExthHeader> {
        self.eh.iter().find(|e| e.tag == tag)
    }

    pub fn add_exthrecord(&mut self, tag: ExthTag, value: &[u8]) -> Result<()> {
        self.add_exthrecord_raw(tag as u32, value)
    }

    pub fn add_exthrecord_raw(&mut self, tag: u32, value: &[u8]) -> Result<()> {
        if value.is_empty() {
            return Err(MobiError::ParamErr);
        }
        let is_string = ExthTag::from_u32(tag)
            .map(|t| get_exthtagmeta_by_tag(t).exth_type == ExthType::String)
            .unwrap_or(false);
        let encode_for = |is_cp1252: bool| -> Vec<u8> {
            if is_string && is_cp1252 {
                utf8_to_cp1252(value)
            } else {
                value.to_vec()
            }
        };

        if self.mh.is_none() {
            return Err(MobiError::InitFailed);
        }
        let data1 = encode_for(self.is_cp1252());
        if self.eh.is_empty()
            && let Some(mh) = self.mh.as_mut()
        {
            mh.exth_flags = Some(0x40);
        }
        self.eh.push(ExthHeader { tag, data: data1 });

        if let Some(next) = self.next.as_mut() {
            if next.mh.is_none() {
                return Err(MobiError::InitFailed);
            }
            let next_cp1252 = !matches!(
                next.mh.as_ref().and_then(|mh| mh.text_encoding),
                Some(Encoding::Utf8)
            );
            let data2 = encode_for(next_cp1252);
            if next.eh.is_empty()
                && let Some(mh) = next.mh.as_mut()
            {
                mh.exth_flags = Some(0x40);
            }
            next.eh.push(ExthHeader { tag, data: data2 });
        }
        Ok(())
    }

    pub fn add_exthrecord_u32(&mut self, tag: ExthTag, value: u32) -> Result<()> {
        self.add_exthrecord(tag, &value.to_be_bytes())
    }

    pub fn delete_exthrecord_by_tag(&mut self, tag: ExthTag) {
        self.delete_exthrecord_by_tag_u32(tag as u32);
    }

    pub fn delete_exthrecord_by_tag_u32(&mut self, tag: u32) {
        self.eh.retain(|e| e.tag != tag);
        if let Some(next) = self.next.as_mut() {
            next.eh.retain(|e| e.tag != tag);
        }
    }

    pub fn decode_exthstring(&self, data: &[u8]) -> Option<String> {
        let utf8_bytes = if self.is_cp1252() {
            cp1252_to_utf8_exact(data)
        } else {
            data.to_vec()
        };
        let s = String::from_utf8_lossy(&utf8_bytes).into_owned();
        Some(decode_htmlentities(&s))
    }

    pub fn get_fullname(&self, max_len: usize) -> Option<String> {
        let mh = self.mh.as_ref()?;
        let raw = mh
            .full_name_raw
            .as_deref()
            .or_else(|| mh.full_name.as_deref().map(str::as_bytes))?;
        let s = if self.is_cp1252() {
            let bytes = cp1252_to_utf8_exact(raw);
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            String::from_utf8_lossy(&raw[..nul]).into_owned()
        };
        if s.len() > max_len {
            let mut end = max_len;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            Some(s[..end].to_string())
        } else {
            Some(s)
        }
    }

    pub fn set_fullname(&mut self, fullname: &str) -> Result<()> {
        if self.mh.is_some() {
            let truncated = if fullname.len() > MOBI_TITLE_SIZEMAX {
                let mut end = MOBI_TITLE_SIZEMAX;
                while !fullname.is_char_boundary(end) {
                    end -= 1;
                }
                &fullname[..end]
            } else {
                fullname
            };
            let raw = if self.is_cp1252() {
                utf8_to_cp1252(truncated.as_bytes())
            } else {
                truncated.as_bytes().to_vec()
            };
            let s = String::from_utf8_lossy(&raw).into_owned();
            if let Some(mh) = self.mh.as_mut() {
                mh.full_name = Some(s.clone());
                mh.full_name_raw = Some(raw.clone());
            }
            if let Some(next) = self.next.as_mut()
                && let Some(mh) = next.mh.as_mut()
            {
                mh.full_name = Some(s);
                mh.full_name_raw = Some(raw);
            }
        }
        Ok(())
    }

    pub fn set_pdbname(&mut self, name: &str) -> Result<()> {
        let is_cp1252 = self.is_cp1252();
        let ph = self.ph.as_mut().ok_or(MobiError::InitFailed)?;
        let raw = if is_cp1252 {
            utf8_to_cp1252(name.as_bytes())
        } else {
            let mut b = name.as_bytes().to_vec();
            b.truncate(PALMDB_NAME_SIZE_MAX);
            b
        };
        let mut out = [0u8; 32];
        let len = raw.len().min(PALMDB_NAME_SIZE_MAX);
        for (i, &c) in raw[..len].iter().enumerate() {
            out[i] = if c.is_ascii_alphanumeric() { c } else { b'_' };
        }
        ph.name_raw = out;
        ph.name = String::from_utf8_lossy(&out[..len]).into_owned();
        Ok(())
    }

    pub fn get_exthsize(&self) -> u32 {
        if self.eh.is_empty() {
            return 0;
        }
        let mut size: usize = 0;
        for rec in &self.eh {
            size += rec.data.len() + 8;
        }
        if size > 0 {
            size += 12;
            size += size % 4;
        }
        if size > u32::MAX as usize {
            0
        } else {
            size as u32
        }
    }

    pub fn get_drmsize(&self) -> u32 {
        if !self.is_encrypted() {
            return 0;
        }
        let enc = self.rh.as_ref().map(|r| r.encryption_type).unwrap_or(0);
        if enc == MOBI_ENCRYPTION_V1 {
            51
        } else {
            self.mh
                .as_ref()
                .and_then(|mh| mh.drm_size)
                .filter(|&s| s > 0)
                .unwrap_or(0)
        }
    }

    pub fn get_records_count(&self) -> u16 {
        self.rec.len().min(u16::MAX as usize) as u16
    }

    pub fn swap_mobidata(&mut self) {
        if let Some(next) = self.next.as_mut() {
            std::mem::swap(&mut self.rh, &mut next.rh);
            std::mem::swap(&mut self.mh, &mut next.mh);
            std::mem::swap(&mut self.eh, &mut next.eh);
        }
    }

    pub fn parse_kf7(&mut self) {
        self.use_kf8 = false;
    }

    pub fn parse_kf8(&mut self) {
        self.use_kf8 = true;
    }

    pub fn remove_hybrid_part(&mut self, remove_kf8: bool) -> Result<()> {
        if !self.is_hybrid() {
            return Ok(());
        }
        if remove_kf8 {
            self.remove_part_kf8()
        } else {
            self.remove_part_kf7()
        }
    }

    fn remove_part_kf7(&mut self) -> Result<()> {
        if self.use_kf8 {
            self.swap_mobidata();
            self.use_kf8 = false;
        }
        let start_kf7 = self
            .mh
            .as_ref()
            .and_then(|m| m.image_index)
            .ok_or(MobiError::InitFailed)? as usize;
        let count_kf7 = self
            .get_exthrecord_by_tag(ExthTag::CountResources)
            .map(|e| decode_exthvalue(&e.data) as usize)
            .ok_or_else(|| MobiError::corrupt("Missing KF7 count resources"))?;

        self.swap_mobidata();
        self.use_kf8 = true;

        let start_kf8 = self
            .mh
            .as_ref()
            .and_then(|m| m.image_index)
            .ok_or(MobiError::InitFailed)? as usize;
        let count_kf8 = self
            .get_exthrecord_by_tag(ExthTag::CountResources)
            .map(|e| decode_exthvalue(&e.data) as usize)
            .ok_or_else(|| MobiError::corrupt("Missing KF8 count resources"))?;

        let boundary = self.kf8_boundary_offset as usize;
        let end_kf7 = start_kf7
            .checked_add(count_kf7)
            .ok_or_else(|| MobiError::corrupt("Invalid KF7 resource range"))?;
        if boundary < count_kf7 || end_kf7 > self.rec.len() {
            return Err(MobiError::corrupt("Invalid KF7 resource range"));
        }
        let extracted: Vec<PdbRecord> = self.rec.drain(start_kf7..end_kf7).collect();
        let new_boundary = boundary - count_kf7;
        let insert_pos = start_kf8
            .checked_add(new_boundary)
            .and_then(|p| p.checked_add(1))
            .ok_or_else(|| MobiError::corrupt("Invalid KF8 resource insert position"))?;
        if insert_pos > self.rec.len() {
            return Err(MobiError::corrupt("Invalid KF8 resource insert position"));
        }
        self.rec.splice(insert_pos..insert_pos, extracted);
        self.rec.drain(0..=new_boundary);
        self.kf8_boundary_offset = MOBI_NOTSET;
        self.next = None;
        if let Some(ph) = self.ph.as_mut() {
            ph.rec_count = self.rec.len() as u16;
        }
        let total_res = (count_kf8 + count_kf7) as u32;
        if let Some(exth) = self
            .eh
            .iter_mut()
            .find(|e| e.tag == ExthTag::CountResources as u32)
            && exth.data.len() == 4
        {
            exth.data = total_res.to_be_bytes().to_vec();
        }
        let text_rec_count = self
            .rh
            .as_ref()
            .map(|r| u32::from(r.text_record_count))
            .unwrap_or(0);
        self.eh.retain(|e| {
            !(e.tag == ExthTag::StartReading as u32 && decode_exthvalue(&e.data) > text_rec_count)
        });
        if let Some(mh) = self.mh.as_mut() {
            if let Some(flags) = mh.exth_flags.as_mut() {
                *flags = (*flags & 0x7ff) | 0x800;
            }
            let delta = count_kf7 as u32;
            for field in [
                &mut mh.fdst_index,
                &mut mh.fcis_index,
                &mut mh.flis_index,
                &mut mh.datp_index,
                &mut mh.datp_rec_index,
            ] {
                if let Some(v) = field.as_mut()
                    && v.saturating_add(delta) < MOBI_NOTSET
                {
                    *v += delta;
                }
            }
        }
        Ok(())
    }

    fn remove_part_kf8(&mut self) -> Result<()> {
        if self.use_kf8 {
            self.swap_mobidata();
            self.use_kf8 = false;
        }
        if self.mh.is_none() {
            return Err(MobiError::InitFailed);
        }
        let start = self.kf8_boundary_offset as usize;
        if start == MOBI_NOTSET as usize || self.rec.len() <= start {
            return Err(MobiError::corrupt("Bad records range data"));
        }
        let end = self.rec.len() - 1;
        self.rec.drain(start..end);

        let srcs = self
            .mh
            .as_ref()
            .and_then(|mh| match (mh.srcs_index, mh.srcs_count) {
                (Some(s), Some(c)) if s != MOBI_NOTSET && c != MOBI_NOTSET => {
                    Some((s as usize, c as usize))
                }
                _ => None,
            });
        if let Some((s, c)) = srcs {
            let end_s = s.saturating_add(c).min(self.rec.len());
            if s < self.rec.len() {
                self.rec.drain(s..end_s);
            }
            if let Some(mh) = self.mh.as_mut() {
                mh.srcs_index = Some(MOBI_NOTSET);
                mh.srcs_count = Some(0);
            }
        }
        if let Some(img_start) = self.mh.as_ref().and_then(|m| m.image_index)
            && img_start != MOBI_NOTSET
        {
            for rec in self.rec.iter_mut().skip(img_start as usize) {
                if rec.data.len() > 4
                    && (rec.data.starts_with(FONT_MAGIC) || rec.data.starts_with(RESC_MAGIC))
                {
                    rec.data.truncate(4);
                }
            }
        }
        self.kf8_boundary_offset = MOBI_NOTSET;
        self.next = None;
        if let Some(ph) = self.ph.as_mut() {
            ph.rec_count = self.rec.len() as u16;
        }
        if let Some(exth) = self
            .eh
            .iter_mut()
            .find(|e| e.tag == ExthTag::Kf8Boundary as u32)
            && exth.data.len() == 4
        {
            exth.data = MOBI_NOTSET.to_be_bytes().to_vec();
        }
        self.delete_exthrecord_by_tag(ExthTag::Kf8CoverUri);
        if let Some(mh) = self.mh.as_mut()
            && let Some(flags) = mh.exth_flags.as_mut()
        {
            *flags &= 0x7ff;
        }
        Ok(())
    }

    /// Decompress all raw text records (RAWML).
    pub fn get_rawml(&self) -> Result<Vec<u8>> {
        if self.is_encrypted() && !self.has_drmkey() {
            return Err(MobiError::FileEncrypted);
        }
        let rh = self
            .rh
            .as_ref()
            .ok_or_else(|| MobiError::corrupt("Record 0 header missing"))?;
        if rh.text_record_count == 0 {
            return Err(MobiError::corrupt("Text records not found"));
        }
        let offset = self.get_kf8offset();
        let text_rec_index = 1 + offset;
        let text_rec_count = usize::from(rh.text_record_count);
        let compression_type = rh.compression_type;
        let extra_flags = self.mh.as_ref().and_then(|mh| mh.extra_flags).unwrap_or(0);
        let huffcdic = if compression_type == MOBI_COMPRESSION_HUFFCDIC {
            Some(parse_huffdic(self)?)
        } else {
            None
        };
        let is_encrypted = self.is_encrypted() && self.has_drmkey();
        let max_rec_size = usize::from(self.get_textrecord_maxsize());
        let init_cap = (rh.text_length as usize)
            .min(text_rec_count.saturating_mul(max_rec_size))
            .min(16 * 1024 * 1024);
        let mut out = Vec::with_capacity(init_cap);

        for i in 0..text_rec_count {
            let Some(rec) = self.rec.get(text_rec_index + i) else {
                break;
            };
            let mut work_buf: Vec<u8>;
            let rec_data: &[u8];
            let extra_size: usize;

            if is_encrypted {
                let mut ex = if compression_type != MOBI_COMPRESSION_HUFFCDIC {
                    if (extra_flags & 0xfffe) != 0 {
                        get_record_extrasize(&rec.data, extra_flags & 0xfffe)?
                    } else {
                        0
                    }
                } else if extra_flags != 0 {
                    get_record_extrasize(&rec.data, extra_flags)?
                } else {
                    0
                };
                if ex > rec.data.len() {
                    return Err(MobiError::corrupt("Extra size exceeds record length"));
                }
                let decrypt_size = rec.data.len() - ex;
                work_buf = rec.data.clone();
                if decrypt_size > 0 {
                    let dec = crate::encryption::buffer_decrypt(&work_buf[..decrypt_size], self)?;
                    work_buf[..decrypt_size].copy_from_slice(&dec);
                }
                if compression_type != MOBI_COMPRESSION_HUFFCDIC && (extra_flags & 1) != 0 {
                    ex = get_record_extrasize(&work_buf, extra_flags)?;
                }
                extra_size = ex;
                rec_data = &work_buf;
            } else {
                extra_size = if extra_flags != 0 {
                    get_record_extrasize(&rec.data, extra_flags)?
                } else {
                    0
                };
                rec_data = &rec.data;
            }

            if extra_size > rec_data.len() {
                return Err(MobiError::corrupt("Extra size exceeds record size"));
            }
            if extra_size == rec_data.len() {
                continue;
            }
            let payload = &rec_data[..rec_data.len() - extra_size];
            match compression_type {
                MOBI_COMPRESSION_NONE => {
                    if payload.len() > max_rec_size {
                        return Err(MobiError::corrupt("Uncompressed text record too large"));
                    }
                    let mut chunk = payload.to_vec();
                    if self.exists_mobiheader() && self.get_fileversion() <= 3 {
                        remove_zeros(&mut chunk);
                    }
                    out.extend_from_slice(&chunk);
                }
                MOBI_COMPRESSION_PALMDOC => {
                    let dec = decompress_lz77(payload, max_rec_size)?;
                    out.extend_from_slice(&dec);
                }
                MOBI_COMPRESSION_HUFFCDIC => {
                    let dec = decompress_huffman(
                        payload,
                        max_rec_size,
                        huffcdic.as_ref().ok_or(MobiError::InitFailed)?,
                    )?;
                    out.extend_from_slice(&dec);
                }
                _ => return Err(MobiError::corrupt("Unknown compression type")),
            }
        }
        Ok(out)
    }

    /// Extract embedded source ZIP archive (`SRCS` record), if present.
    pub fn get_embedded_source(&self) -> Result<Option<&[u8]>> {
        let header = if self.is_hybrid() && self.use_kf8 {
            self.next.as_ref().and_then(|n| n.mh.as_ref())
        } else {
            self.mh.as_ref()
        };
        let Some(mh) = header else { return Ok(None) };
        let (Some(idx), Some(cnt)) = (mh.srcs_index, mh.srcs_count) else {
            return Ok(None);
        };
        if idx == MOBI_NOTSET || cnt == 0 {
            return Ok(None);
        }
        let Some(rec) = self.get_record_by_seqnumber(idx as usize) else {
            return Ok(None);
        };
        let archive_offset = 16usize;
        if rec.data.len() <= archive_offset {
            return Err(MobiError::corrupt("Wrong size of SRCS resource"));
        }
        if !rec.data.starts_with(SRCS_MAGIC) {
            return Err(MobiError::corrupt("Wrong magic for SRCS resource"));
        }
        Ok(Some(&rec.data[archive_offset..]))
    }

    /// Extract embedded conversion log (`CMET` record), if present.
    pub fn get_embedded_log(&self) -> Result<Option<&[u8]>> {
        let header = if self.is_hybrid() && self.use_kf8 {
            self.next.as_ref().and_then(|n| n.mh.as_ref())
        } else {
            self.mh.as_ref()
        };
        let Some(mh) = header else { return Ok(None) };
        let (Some(idx), Some(cnt)) = (mh.srcs_index, mh.srcs_count) else {
            return Ok(None);
        };
        if idx == MOBI_NOTSET || cnt < 2 {
            return Ok(None);
        }
        let Some(rec) = self.get_record_by_seqnumber(idx as usize + 1) else {
            return Ok(None);
        };
        let log_offset = 12usize;
        if rec.data.len() <= log_offset {
            return Err(MobiError::corrupt("Wrong size of CMET resource"));
        }
        let mut buf = BufferRef::new(&rec.data);
        if !buf.match_magic(CMET_MAGIC) {
            return Err(MobiError::corrupt("Wrong magic for CMET resource"));
        }
        buf.set_pos(8)?;
        let log_length = buf.get32()? as usize;
        let log_data = buf.get_slice(log_length)?;
        Ok(Some(log_data))
    }

    pub fn drm_setkey(&mut self, pid: Option<&str>) -> Result<()> {
        crate::encryption::drmkey_set(self, pid)
    }

    pub fn drm_setkey_serial(&mut self, serial: &str) -> Result<()> {
        crate::encryption::drmkey_set_serial(self, serial)
    }

    pub fn drm_addvoucher(
        &mut self,
        serial: Option<&str>,
        valid_from: i64,
        valid_to: i64,
        tamperkeys: &[ExthTag],
    ) -> Result<()> {
        crate::encryption::voucher_add(self, serial, valid_from, valid_to, tamperkeys)
    }

    pub fn drm_delkey(&mut self) {
        crate::encryption::drmkey_delete(self);
    }

    pub fn drm_decrypt(&mut self) -> Result<()> {
        crate::encryption::drm_decrypt(self)
    }

    pub fn drm_encrypt(&mut self) -> Result<()> {
        crate::encryption::drm_encrypt(self)
    }
}

/// Convenience helper: copy `len` zero bytes into a `Vec<u8>` buffer via `MobiBuffer`.
#[allow(dead_code)]
pub fn write_zeros_buf(buf: &mut MobiBuffer, count: usize) -> Result<()> {
    buf.add_zeros(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_locale_number_non_ascii_no_panic() {
        assert_eq!(get_locale_number("漢"), 0);
        assert_eq!(get_locale_number("é"), 0);
        assert_eq!(get_locale_number("a漢"), 0);
        assert_eq!(get_locale_number("en-us"), 0x0409);
    }

    #[test]
    fn test_set_fullname_multibyte_boundary_no_panic() {
        let mut m = MobiData::new();
        m.mh = Some(MobiHeader::default());
        // 1023 ASCII bytes + 3-byte UTF-8 char straddling MOBI_TITLE_SIZEMAX (1024)
        let mut title = "a".repeat(MOBI_TITLE_SIZEMAX - 1);
        title.push('漢');
        m.set_fullname(&title).unwrap();
        let stored = m.mh.as_ref().unwrap().full_name.as_deref().unwrap();
        assert_eq!(stored.len(), MOBI_TITLE_SIZEMAX - 1);
    }

    #[test]
    fn test_get_rawml_huge_text_length_no_oom() {
        let mut m = MobiData::new();
        m.rh = Some(Record0Header {
            compression_type: MOBI_COMPRESSION_NONE,
            text_length: u32::MAX,
            text_record_count: 1,
            text_record_size: 4096,
            encryption_type: 0,
            unknown1: 0,
        });
        m.rec.push(PdbRecord::default());
        m.rec.push(PdbRecord {
            data: b"hello".to_vec(),
            ..PdbRecord::default()
        });
        assert_eq!(m.get_rawml().unwrap(), b"hello");
    }
}
