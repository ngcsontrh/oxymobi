//! Core types, constants, and enums ported from libmobi `mobi.h`, `util.h`, `index.h`, and `encryption.h`.

pub const MOBI_NOTSET: u32 = u32::MAX;

pub const MOBI_ENCRYPTION_NONE: u16 = 0;
pub const MOBI_ENCRYPTION_V1: u16 = 1;
pub const MOBI_ENCRYPTION_V2: u16 = 2;

pub const MOBI_COMPRESSION_NONE: u16 = 1;
pub const MOBI_COMPRESSION_PALMDOC: u16 = 2;
pub const MOBI_COMPRESSION_HUFFCDIC: u16 = 17480;

pub const AUDI_MAGIC: &[u8] = b"AUDI";
pub const CDIC_MAGIC: &[u8] = b"CDIC";
pub const CMET_MAGIC: &[u8] = b"CMET";
pub const EXTH_MAGIC: &[u8] = b"EXTH";
pub const FDST_MAGIC: &[u8] = b"FDST";
pub const FONT_MAGIC: &[u8] = b"FONT";
pub const HUFF_MAGIC: &[u8] = b"HUFF";
pub const IDXT_MAGIC: &[u8] = b"IDXT";
pub const INDX_MAGIC: &[u8] = b"INDX";
pub const LIGT_MAGIC: &[u8] = b"LIGT";
pub const MOBI_MAGIC: &[u8] = b"MOBI";
pub const ORDT_MAGIC: &[u8] = b"ORDT";
pub const RESC_MAGIC: &[u8] = b"RESC";
pub const SRCS_MAGIC: &[u8] = b"SRCS";
pub const TAGX_MAGIC: &[u8] = b"TAGX";
pub const VIDE_MAGIC: &[u8] = b"VIDE";
pub const BOUNDARY_MAGIC: &[u8] = b"BOUNDARY";
pub const EOF_MAGIC: &[u8] = b"\xe9\x8e\r\n";
pub const REPLICA_MAGIC: &[u8] = b"%MOP";
pub const FLIS_MAGIC: &[u8] = b"FLIS";
pub const FCIS_MAGIC: &[u8] = b"FCIS";

pub const EPOCH_MAC_DIFF: u64 = 2_082_844_800;

pub const PALMDB_HEADER_LEN: usize = 78;
pub const PALMDB_NAME_SIZE_MAX: usize = 32;
pub const PALMDB_RECORD_INFO_SIZE: usize = 8;

pub const PALMDB_ATTRIBUTE_DEFAULT: u16 = 0;
pub const PALMDB_VERSION_DEFAULT: u16 = 0;
pub const PALMDB_MODNUM_DEFAULT: u32 = 0;
pub const PALMDB_APPINFO_DEFAULT: u32 = 0;
pub const PALMDB_SORTINFO_DEFAULT: u32 = 0;
pub const PALMDB_TYPE_DEFAULT: &str = "BOOK";
pub const PALMDB_CREATOR_DEFAULT: &str = "MOBI";
pub const PALMDB_NEXTREC_DEFAULT: u32 = 0;

pub const RECORD0_HEADER_LEN: usize = 16;
pub const RECORD0_TEXT_SIZE_MAX: usize = 4096;
pub const RECORD0_FULLNAME_SIZE_MAX: usize = 1024;

pub const CDIC_HEADER_LEN: usize = 16;
pub const CDIC_RECORD_MAXCNT: usize = 1024;
pub const HUFF_CODELEN_MAX: usize = 16;
pub const HUFF_HEADER_LEN: usize = 24;
pub const HUFF_RECORD_MAXCNT: usize = 1024;
pub const HUFF_RECORD_MINSIZE: usize = 2584;
pub const FONT_HEADER_LEN: usize = 24;
pub const MEDIA_HEADER_LEN: usize = 12;
pub const FONT_SIZEMAX: usize = 50 * 1024 * 1024;
pub const RAWTEXT_SIZEMAX: usize = 0x0fff_ffff;
pub const MOBI_TITLE_SIZEMAX: usize = 1024;

pub const MOBI_HEADER_V2_SIZE: u32 = 0x18;
pub const MOBI_HEADER_V3_SIZE: u32 = 0x74;
pub const MOBI_HEADER_V4_SIZE: u32 = 0xd0;
pub const MOBI_HEADER_V5_SIZE: u32 = 0xe4;
pub const MOBI_HEADER_V6_SIZE: u32 = 0xe4;
pub const MOBI_HEADER_V6_EXT_SIZE: u32 = 0xe8;
pub const MOBI_HEADER_V7_SIZE: u32 = 0xe4;

/// EXTH record value types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExthType {
    Numeric = 0,
    String = 1,
    Binary = 2,
}

/// EXTH record tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ExthTag {
    DrmServer = 1,
    DrmCommerce = 2,
    DrmEbookBase = 3,

    Title = 99,
    Author = 100,
    Publisher = 101,
    Imprint = 102,
    Description = 103,
    Isbn = 104,
    Subject = 105,
    PublishingDate = 106,
    Review = 107,
    Contributor = 108,
    Rights = 109,
    SubjectCode = 110,
    Type = 111,
    Source = 112,
    Asin = 113,
    Version = 114,
    Sample = 115,
    StartReading = 116,
    Adult = 117,
    Price = 118,
    Currency = 119,
    Kf8Boundary = 121,
    FixedLayout = 122,
    BookType = 123,
    OrientationLock = 124,
    CountResources = 125,
    OrigResolution = 126,
    ZeroGutter = 127,
    ZeroMargin = 128,
    Kf8CoverUri = 129,
    RescOffset = 131,
    RegionMagni = 132,

    DictName = 200,
    CoverOffset = 201,
    ThumbOffset = 202,
    HasFakeCover = 203,
    CreatorSoft = 204,
    CreatorMajor = 205,
    CreatorMinor = 206,
    CreatorBuild = 207,
    Watermark = 208,
    TamperKeys = 209,

    FontSignature = 300,

    ClippingLimit = 401,
    PublisherLimit = 402,
    Unk403 = 403,
    TtsDisable = 404,
    ReadForFree = 405,
    Rental = 406,
    Unk407 = 407,
    Unk450 = 450,
    Unk451 = 451,
    Unk452 = 452,
    Unk453 = 453,

    DocType = 501,
    LastUpdate = 502,
    UpdatedTitle = 503,
    Asin504 = 504,
    TitleFileAs = 508,
    CreatorFileAs = 517,
    PublisherFileAs = 522,
    Language = 524,
    Alignment = 525,
    CreatorString = 526,
    PageDir = 527,
    OverrideFonts = 528,
    SourceDesc = 529,
    DictLangIn = 531,
    DictLangOut = 532,
    InputSource = 534,
    CreatorBuildRev = 535,
}

impl ExthTag {
    pub fn from_u32(val: u32) -> Option<Self> {
        Some(match val {
            1 => Self::DrmServer,
            2 => Self::DrmCommerce,
            3 => Self::DrmEbookBase,
            99 => Self::Title,
            100 => Self::Author,
            101 => Self::Publisher,
            102 => Self::Imprint,
            103 => Self::Description,
            104 => Self::Isbn,
            105 => Self::Subject,
            106 => Self::PublishingDate,
            107 => Self::Review,
            108 => Self::Contributor,
            109 => Self::Rights,
            110 => Self::SubjectCode,
            111 => Self::Type,
            112 => Self::Source,
            113 => Self::Asin,
            114 => Self::Version,
            115 => Self::Sample,
            116 => Self::StartReading,
            117 => Self::Adult,
            118 => Self::Price,
            119 => Self::Currency,
            121 => Self::Kf8Boundary,
            122 => Self::FixedLayout,
            123 => Self::BookType,
            124 => Self::OrientationLock,
            125 => Self::CountResources,
            126 => Self::OrigResolution,
            127 => Self::ZeroGutter,
            128 => Self::ZeroMargin,
            129 => Self::Kf8CoverUri,
            131 => Self::RescOffset,
            132 => Self::RegionMagni,
            200 => Self::DictName,
            201 => Self::CoverOffset,
            202 => Self::ThumbOffset,
            203 => Self::HasFakeCover,
            204 => Self::CreatorSoft,
            205 => Self::CreatorMajor,
            206 => Self::CreatorMinor,
            207 => Self::CreatorBuild,
            208 => Self::Watermark,
            209 => Self::TamperKeys,
            300 => Self::FontSignature,
            401 => Self::ClippingLimit,
            402 => Self::PublisherLimit,
            403 => Self::Unk403,
            404 => Self::TtsDisable,
            405 => Self::ReadForFree,
            406 => Self::Rental,
            407 => Self::Unk407,
            450 => Self::Unk450,
            451 => Self::Unk451,
            452 => Self::Unk452,
            453 => Self::Unk453,
            501 => Self::DocType,
            502 => Self::LastUpdate,
            503 => Self::UpdatedTitle,
            504 => Self::Asin504,
            508 => Self::TitleFileAs,
            517 => Self::CreatorFileAs,
            522 => Self::PublisherFileAs,
            524 => Self::Language,
            525 => Self::Alignment,
            526 => Self::CreatorString,
            527 => Self::PageDir,
            528 => Self::OverrideFonts,
            529 => Self::SourceDesc,
            531 => Self::DictLangIn,
            532 => Self::DictLangOut,
            534 => Self::InputSource,
            535 => Self::CreatorBuildRev,
            _ => return None,
        })
    }
}

/// Metadata describing an EXTH tag.
#[derive(Debug, Clone, Copy)]
pub struct ExthMeta {
    pub tag: Option<ExthTag>,
    pub exth_type: ExthType,
    pub name: &'static str,
}

/// File types stored in database records or reconstructed parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileType {
    #[default]
    Unknown,
    Html,
    Css,
    Svg,
    Opf,
    Ncx,
    Jpg,
    Gif,
    Png,
    Bmp,
    Otf,
    Ttf,
    Mp3,
    Mpg,
    Pdf,
    Font,
    Audio,
    Video,
    Break,
}

/// Metadata for a `FileType`.
#[derive(Debug, Clone, Copy)]
pub struct FileMeta {
    pub file_type: FileType,
    pub extension: &'static str,
    pub mime_type: &'static str,
}

/// Text encoding stored in MOBI header offset 28.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum Encoding {
    Cp1252 = 1252,
    #[default]
    Utf8 = 65001,
    Utf16 = 65002,
}

impl Encoding {
    pub fn from_u32(val: u32) -> Self {
        match val {
            1252 => Self::Cp1252,
            65002 => Self::Utf16,
            _ => Self::Utf8,
        }
    }
}

/// PalmDOC database header (78 bytes).
#[derive(Debug, Clone, Default)]
pub struct PdbHeader {
    pub name: String,
    pub name_raw: [u8; 32],
    pub attributes: u16,
    pub version: u16,
    pub ctime: u32,
    pub mtime: u32,
    pub btime: u32,
    pub mod_num: u32,
    pub appinfo_offset: u32,
    pub sortinfo_offset: u32,
    pub db_type: [u8; 4],
    pub creator: [u8; 4],
    pub uid: u32,
    pub next_rec: u32,
    pub rec_count: u16,
}

/// Metadata and raw data of a single PDB record.
#[derive(Debug, Clone, Default)]
pub struct PdbRecord {
    pub offset: u32,
    pub attributes: u8,
    pub uid: u32,
    pub data: Vec<u8>,
}

/// Single EXTH metadata record.
#[derive(Debug, Clone)]
pub struct ExthHeader {
    pub tag: u32,
    pub data: Vec<u8>,
}

/// Record 0 PalmDOC extended header (16 bytes).
#[derive(Debug, Clone, Default)]
pub struct Record0Header {
    pub compression_type: u16,
    pub text_length: u32,
    pub text_record_count: u16,
    pub text_record_size: u16,
    pub encryption_type: u16,
    pub unknown1: u16,
}

/// MOBI header following Record 0 header.
#[derive(Debug, Clone, Default)]
pub struct MobiHeader {
    pub mobi_magic: [u8; 4],
    pub header_length: Option<u32>,
    pub mobi_type: Option<u32>,
    pub text_encoding: Option<Encoding>,
    pub uid: Option<u32>,
    pub version: Option<u32>,
    pub orth_index: Option<u32>,
    pub infl_index: Option<u32>,
    pub names_index: Option<u32>,
    pub keys_index: Option<u32>,
    pub extra0_index: Option<u32>,
    pub extra1_index: Option<u32>,
    pub extra2_index: Option<u32>,
    pub extra3_index: Option<u32>,
    pub extra4_index: Option<u32>,
    pub extra5_index: Option<u32>,
    pub non_text_index: Option<u32>,
    pub full_name_offset: Option<u32>,
    pub full_name_length: Option<u32>,
    pub locale: Option<u32>,
    pub dict_input_lang: Option<u32>,
    pub dict_output_lang: Option<u32>,
    pub min_version: Option<u32>,
    pub image_index: Option<u32>,
    pub huff_rec_index: Option<u32>,
    pub huff_rec_count: Option<u32>,
    pub datp_rec_index: Option<u32>,
    pub datp_rec_count: Option<u32>,
    pub exth_flags: Option<u32>,
    pub unknown6: Option<u32>,
    pub drm_offset: Option<u32>,
    pub drm_count: Option<u32>,
    pub drm_size: Option<u32>,
    pub drm_flags: Option<u32>,
    pub first_text_index: Option<u16>,
    pub last_text_index: Option<u16>,
    pub fdst_index: Option<u32>,
    pub fdst_section_count: Option<u32>,
    pub fcis_index: Option<u32>,
    pub fcis_count: Option<u32>,
    pub flis_index: Option<u32>,
    pub flis_count: Option<u32>,
    pub unknown10: Option<u32>,
    pub unknown11: Option<u32>,
    pub srcs_index: Option<u32>,
    pub srcs_count: Option<u32>,
    pub unknown12: Option<u32>,
    pub unknown13: Option<u32>,
    pub extra_flags: Option<u16>,
    pub ncx_index: Option<u32>,
    pub unknown14: Option<u32>,
    pub fragment_index: Option<u32>,
    pub unknown15: Option<u32>,
    pub skeleton_index: Option<u32>,
    pub datp_index: Option<u32>,
    pub unknown16: Option<u32>,
    pub guide_index: Option<u32>,
    pub unknown17: Option<u32>,
    pub unknown18: Option<u32>,
    pub unknown19: Option<u32>,
    pub unknown20: Option<u32>,
    pub full_name: Option<String>,
    /// Raw trailing bytes of full_name as stored in record 0 (preserving CP1252 if needed).
    pub full_name_raw: Option<Vec<u8>>,
}

/// DRM cookie (voucher) entry for DRM v2 encryption.
#[derive(Debug, Clone)]
pub struct DrmCookie {
    pub pid: Option<[u8; 8]>,
    pub valid_from: u32,
    pub valid_to: u32,
}

/// Internal DRM state.
#[derive(Debug, Clone, Default)]
pub struct MobiDrm {
    pub key: Option<[u8; 16]>,
    pub cookies: Vec<DrmCookie>,
}

/// Header & EXTH data for one part of a hybrid KF7/KF8 document.
#[derive(Debug, Clone, Default)]
pub struct MobiSubData {
    pub rh: Option<Record0Header>,
    pub mh: Option<MobiHeader>,
    pub eh: Vec<ExthHeader>,
    pub drm: MobiDrm,
}

/// Main structure holding all metadata and unparsed records of a MOBI document.
///
/// For hybrid KF7/KF8 documents, `next` holds the inactive part's headers/EXTH/DRM,
/// while `ph` and `rec` are shared directly at the top level.
#[derive(Debug, Clone)]
pub struct MobiData {
    pub use_kf8: bool,
    pub kf8_boundary_offset: u32,
    pub ph: Option<PdbHeader>,
    pub rh: Option<Record0Header>,
    pub mh: Option<MobiHeader>,
    pub eh: Vec<ExthHeader>,
    pub rec: Vec<PdbRecord>,
    pub drm: MobiDrm,
    pub next: Option<Box<MobiSubData>>,
}

impl Default for MobiData {
    fn default() -> Self {
        Self::new()
    }
}

impl MobiData {
    pub fn new() -> Self {
        Self {
            use_kf8: true,
            kf8_boundary_offset: MOBI_NOTSET,
            ph: None,
            rh: None,
            mh: None,
            eh: Vec::new(),
            rec: Vec::new(),
            drm: MobiDrm::default(),
            next: None,
        }
    }
}

/// Parsed FDST record describing offsets of sections in RAWML text.
#[derive(Debug, Clone, Default)]
pub struct MobiFdst {
    pub fdst_section_count: usize,
    pub fdst_section_starts: Vec<u32>,
    pub fdst_section_ends: Vec<u32>,
}

/// Parsed tag for an index entry.
#[derive(Debug, Clone, Default)]
pub struct IndexTag {
    pub tagid: usize,
    pub tagvalues: Vec<u32>,
}

/// Parsed INDX index entry.
#[derive(Debug, Clone, Default)]
pub struct IndexEntry {
    pub label: Vec<u8>,
    pub tags: Vec<IndexTag>,
}

impl IndexEntry {
    pub fn label_str(&self) -> String {
        String::from_utf8_lossy(&self.label).into_owned()
    }
}

/// Parsed INDX record collection.
#[derive(Debug, Clone, Default)]
pub struct MobiIndx {
    pub index_type: usize,
    pub entries_count: usize,
    pub encoding: Encoding,
    pub total_entries_count: usize,
    pub ordt_offset: usize,
    pub ligt_offset: usize,
    pub ligt_entries_count: usize,
    pub cncx_records_count: usize,
    pub cncx_records: Vec<Vec<u8>>,
    pub entries: Vec<IndexEntry>,
    pub orth_index_name: Option<String>,
}

/// Reconstructed source file part.
#[derive(Debug, Clone, Default)]
pub struct MobiPart {
    pub uid: usize,
    pub file_type: FileType,
    pub data: Vec<u8>,
}

/// Main structure containing reconstructed source parts and parsed indices.
#[derive(Debug, Clone, Default)]
pub struct MobiRawml {
    pub version: usize,
    pub fdst: Option<MobiFdst>,
    pub skel: Option<MobiIndx>,
    pub frag: Option<MobiIndx>,
    pub guide: Option<MobiIndx>,
    pub ncx: Option<MobiIndx>,
    pub orth: Option<MobiIndx>,
    pub infl: Option<MobiIndx>,
    pub flow: Vec<MobiPart>,
    pub markup: Vec<MobiPart>,
    pub resources: Vec<MobiPart>,
}

impl MobiRawml {
    pub fn new(m: &MobiData) -> Self {
        Self {
            version: m.get_fileversion(),
            ..Default::default()
        }
    }

    pub fn is_kf8(&self) -> bool {
        self.version != MOBI_NOTSET as usize && self.version >= 8
    }

    pub fn get_flow_by_uid(&self, uid: usize) -> Option<&MobiPart> {
        self.flow.iter().find(|p| p.uid == uid)
    }

    pub fn get_flow_by_fid(&self, fid: &str) -> Option<&MobiPart> {
        let mut id = 0u32;
        if crate::util::base32_decode(&mut id, fid).is_err() {
            return None;
        }
        self.get_flow_by_uid(id as usize)
    }

    pub fn get_resource_by_uid(&self, uid: usize) -> Option<&MobiPart> {
        self.resources.iter().find(|p| p.uid == uid)
    }

    pub fn get_resource_by_fid(&self, fid: &str) -> Option<&MobiPart> {
        let mut id = 0u32;
        if crate::util::base32_decode(&mut id, fid).is_err() {
            return None;
        }
        self.get_resource_by_uid(id as usize)
    }

    pub fn get_part_by_uid(&self, uid: usize) -> Option<&MobiPart> {
        self.markup.iter().find(|p| p.uid == uid)
    }

    pub fn get_resourcetype_by_uid(&self, uid: usize) -> FileType {
        self.get_resource_by_uid(uid)
            .map(|p| p.file_type)
            .unwrap_or(FileType::Unknown)
    }
}
