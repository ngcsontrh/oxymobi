//! C ABI struct layouts, libc allocation helpers, and lifecycle functions
//! ported from libmobi `memory.c` and `mobi.h`.
//!
//! # Safety
//! Exported C ABI functions require callers to uphold the pointer validity,
//! alignment, and ownership contracts specified in `src/mobi.h`.

#![allow(
    non_camel_case_types,
    non_snake_case,
    dead_code,
    clippy::missing_safety_doc
)]

#[cfg(not(all(target_os = "windows", target_pointer_width = "64")))]
use std::ffi::c_long;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::ptr;

use crate::types::{
    ExthHeader, FileType, IndexEntry, MOBI_NOTSET, MobiData as RustMobiData, MobiFdst, MobiHeader,
    MobiIndx, MobiPart, MobiRawml, PdbHeader, PdbRecord, Record0Header,
};

// Minimal libc FFI declarations (zero external Rust crate dependencies).
#[repr(C)]
pub struct FILE {
    _private: [u8; 0],
}

#[repr(C)]
pub struct tm {
    _private: [u8; 0],
}

#[cfg(all(target_os = "windows", target_pointer_width = "64"))]
pub type c_time_t = i64;
#[cfg(not(all(target_os = "windows", target_pointer_width = "64")))]
pub type c_time_t = c_long;

unsafe extern "C" {
    pub fn malloc(size: usize) -> *mut c_void;
    pub fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    pub fn free(ptr: *mut c_void);
    pub fn fread(ptr: *mut c_void, size: usize, nmemb: usize, stream: *mut FILE) -> usize;
    pub fn fwrite(ptr: *const c_void, size: usize, nmemb: usize, stream: *mut FILE) -> usize;
    pub fn ferror(stream: *mut FILE) -> c_int;
    pub fn localtime(timep: *const c_time_t) -> *mut tm;
}

// Integer-backed C enum aliases (ABI-identical to C enums and UB-free for unknown tags).
pub type MOBI_RET = c_int;
pub type MOBIExthType = c_int;
pub type MOBIExthTag = c_uint;
pub type MOBIFiletype = c_int;
pub type MOBIEncoding = c_uint;

pub const MOBI_SUCCESS: MOBI_RET = 0;
pub const MOBI_ERROR: MOBI_RET = 1;
pub const MOBI_PARAM_ERR: MOBI_RET = 2;
pub const MOBI_DATA_CORRUPT: MOBI_RET = 3;
pub const MOBI_FILE_NOT_FOUND: MOBI_RET = 4;
pub const MOBI_FILE_ENCRYPTED: MOBI_RET = 5;
pub const MOBI_FILE_UNSUPPORTED: MOBI_RET = 6;
pub const MOBI_MALLOC_FAILED: MOBI_RET = 7;
pub const MOBI_INIT_FAILED: MOBI_RET = 8;
pub const MOBI_BUFFER_END: MOBI_RET = 9;
pub const MOBI_XML_ERR: MOBI_RET = 10;
pub const MOBI_DRM_PIDINV: MOBI_RET = 11;
pub const MOBI_DRM_KEYNOTFOUND: MOBI_RET = 12;
pub const MOBI_DRM_UNSUPPORTED: MOBI_RET = 13;
pub const MOBI_WRITE_FAILED: MOBI_RET = 14;
pub const MOBI_DRM_EXPIRED: MOBI_RET = 15;
pub const MOBI_DRM_RANDOM_ERR: MOBI_RET = 16;

pub const EXTH_NUMERIC: MOBIExthType = 0;
pub const EXTH_STRING: MOBIExthType = 1;
pub const EXTH_BINARY: MOBIExthType = 2;

pub const T_UNKNOWN: MOBIFiletype = 0;
pub const T_HTML: MOBIFiletype = 1;
pub const T_CSS: MOBIFiletype = 2;
pub const T_SVG: MOBIFiletype = 3;
pub const T_OPF: MOBIFiletype = 4;
pub const T_NCX: MOBIFiletype = 5;
pub const T_JPG: MOBIFiletype = 6;
pub const T_GIF: MOBIFiletype = 7;
pub const T_PNG: MOBIFiletype = 8;
pub const T_BMP: MOBIFiletype = 9;
pub const T_OTF: MOBIFiletype = 10;
pub const T_TTF: MOBIFiletype = 11;
pub const T_MP3: MOBIFiletype = 12;
pub const T_MPG: MOBIFiletype = 13;
pub const T_PDF: MOBIFiletype = 14;
pub const T_FONT: MOBIFiletype = 15;
pub const T_AUDIO: MOBIFiletype = 16;
pub const T_VIDEO: MOBIFiletype = 17;
pub const T_BREAK: MOBIFiletype = 18;

pub const MOBI_CP1252: MOBIEncoding = 1252;
pub const MOBI_UTF8: MOBIEncoding = 65001;
pub const MOBI_UTF16: MOBIEncoding = 65002;

pub fn filetype_to_c(ft: FileType) -> MOBIFiletype {
    match ft {
        FileType::Unknown => T_UNKNOWN,
        FileType::Html => T_HTML,
        FileType::Css => T_CSS,
        FileType::Svg => T_SVG,
        FileType::Opf => T_OPF,
        FileType::Ncx => T_NCX,
        FileType::Jpg => T_JPG,
        FileType::Gif => T_GIF,
        FileType::Png => T_PNG,
        FileType::Bmp => T_BMP,
        FileType::Otf => T_OTF,
        FileType::Ttf => T_TTF,
        FileType::Mp3 => T_MP3,
        FileType::Mpg => T_MPG,
        FileType::Pdf => T_PDF,
        FileType::Font => T_FONT,
        FileType::Audio => T_AUDIO,
        FileType::Video => T_VIDEO,
        FileType::Break => T_BREAK,
    }
}

pub fn filetype_from_c(ft: MOBIFiletype) -> FileType {
    match ft {
        T_HTML => FileType::Html,
        T_CSS => FileType::Css,
        T_SVG => FileType::Svg,
        T_OPF => FileType::Opf,
        T_NCX => FileType::Ncx,
        T_JPG => FileType::Jpg,
        T_GIF => FileType::Gif,
        T_PNG => FileType::Png,
        T_BMP => FileType::Bmp,
        T_OTF => FileType::Otf,
        T_TTF => FileType::Ttf,
        T_MP3 => FileType::Mp3,
        T_MPG => FileType::Mpg,
        T_PDF => FileType::Pdf,
        T_FONT => FileType::Font,
        T_AUDIO => FileType::Audio,
        T_VIDEO => FileType::Video,
        T_BREAK => FileType::Break,
        _ => FileType::Unknown,
    }
}

// Exact #[repr(C)] structs mirroring src/mobi.h.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOBIFileMeta {
    pub r#type: MOBIFiletype,
    pub extension: [c_char; 5],
    pub mime_type: [c_char; 30],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOBIPdbHeader {
    pub name: [c_char; 33],
    pub attributes: u16,
    pub version: u16,
    pub ctime: u32,
    pub mtime: u32,
    pub btime: u32,
    pub mod_num: u32,
    pub appinfo_offset: u32,
    pub sortinfo_offset: u32,
    pub r#type: [c_char; 5],
    pub creator: [c_char; 5],
    pub uid: u32,
    pub next_rec: u32,
    pub rec_count: u16,
}

#[repr(C)]
pub struct MOBIPdbRecord {
    pub offset: u32,
    pub size: usize,
    pub attributes: u8,
    pub uid: u32,
    pub data: *mut u8,
    pub next: *mut MOBIPdbRecord,
}

#[repr(C)]
pub struct MOBIExthHeader {
    pub tag: u32,
    pub size: u32,
    pub data: *mut c_void,
    pub next: *mut MOBIExthHeader,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOBIExthMeta {
    pub tag: MOBIExthTag,
    pub r#type: MOBIExthType,
    pub name: *mut c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOBIRecord0Header {
    pub compression_type: u16,
    pub text_length: u32,
    pub text_record_count: u16,
    pub text_record_size: u16,
    pub encryption_type: u16,
    pub unknown1: u16,
}

#[repr(C)]
pub struct MOBIMobiHeader {
    pub mobi_magic: [c_char; 5],
    pub header_length: *mut u32,
    pub mobi_type: *mut u32,
    pub text_encoding: *mut MOBIEncoding,
    pub uid: *mut u32,
    pub version: *mut u32,
    pub orth_index: *mut u32,
    pub infl_index: *mut u32,
    pub names_index: *mut u32,
    pub keys_index: *mut u32,
    pub extra0_index: *mut u32,
    pub extra1_index: *mut u32,
    pub extra2_index: *mut u32,
    pub extra3_index: *mut u32,
    pub extra4_index: *mut u32,
    pub extra5_index: *mut u32,
    pub non_text_index: *mut u32,
    pub full_name_offset: *mut u32,
    pub full_name_length: *mut u32,
    pub locale: *mut u32,
    pub dict_input_lang: *mut u32,
    pub dict_output_lang: *mut u32,
    pub min_version: *mut u32,
    pub image_index: *mut u32,
    pub huff_rec_index: *mut u32,
    pub huff_rec_count: *mut u32,
    pub datp_rec_index: *mut u32,
    pub datp_rec_count: *mut u32,
    pub exth_flags: *mut u32,
    pub unknown6: *mut u32,
    pub drm_offset: *mut u32,
    pub drm_count: *mut u32,
    pub drm_size: *mut u32,
    pub drm_flags: *mut u32,
    pub first_text_index: *mut u16,
    pub last_text_index: *mut u16,
    pub fdst_index: *mut u32,
    pub fdst_section_count: *mut u32,
    pub fcis_index: *mut u32,
    pub fcis_count: *mut u32,
    pub flis_index: *mut u32,
    pub flis_count: *mut u32,
    pub unknown10: *mut u32,
    pub unknown11: *mut u32,
    pub srcs_index: *mut u32,
    pub srcs_count: *mut u32,
    pub unknown12: *mut u32,
    pub unknown13: *mut u32,
    pub extra_flags: *mut u16,
    pub ncx_index: *mut u32,
    pub unknown14: *mut u32,
    pub fragment_index: *mut u32,
    pub unknown15: *mut u32,
    pub skeleton_index: *mut u32,
    pub datp_index: *mut u32,
    pub unknown16: *mut u32,
    pub guide_index: *mut u32,
    pub unknown17: *mut u32,
    pub unknown18: *mut u32,
    pub unknown19: *mut u32,
    pub unknown20: *mut u32,
    pub full_name: *mut c_char,
}

#[repr(C)]
pub struct MOBIData {
    pub use_kf8: bool,
    pub kf8_boundary_offset: u32,
    pub drm_key: *mut u8,
    pub ph: *mut MOBIPdbHeader,
    pub rh: *mut MOBIRecord0Header,
    pub mh: *mut MOBIMobiHeader,
    pub eh: *mut MOBIExthHeader,
    pub rec: *mut MOBIPdbRecord,
    pub next: *mut MOBIData,
    pub internals: *mut c_void,
}

#[repr(C)]
pub struct MOBIFdst {
    pub fdst_section_count: usize,
    pub fdst_section_starts: *mut u32,
    pub fdst_section_ends: *mut u32,
}

#[repr(C)]
pub struct MOBIIndexTag {
    pub tagid: usize,
    pub tagvalues_count: usize,
    pub tagvalues: *mut u32,
}

#[repr(C)]
pub struct MOBIIndexEntry {
    pub label: *mut c_char,
    pub tags_count: usize,
    pub tags: *mut MOBIIndexTag,
}

#[repr(C)]
pub struct MOBIIndx {
    pub r#type: usize,
    pub entries_count: usize,
    pub encoding: MOBIEncoding,
    pub total_entries_count: usize,
    pub ordt_offset: usize,
    pub ligt_offset: usize,
    pub ligt_entries_count: usize,
    pub cncx_records_count: usize,
    pub cncx_record: *mut MOBIPdbRecord,
    pub entries: *mut MOBIIndexEntry,
    pub orth_index_name: *mut c_char,
}

#[repr(C)]
pub struct MOBIPart {
    pub uid: usize,
    pub r#type: MOBIFiletype,
    pub size: usize,
    pub data: *mut u8,
    pub next: *mut MOBIPart,
}

#[repr(C)]
pub struct MOBIRawml {
    pub version: usize,
    pub fdst: *mut MOBIFdst,
    pub skel: *mut MOBIIndx,
    pub frag: *mut MOBIIndx,
    pub guide: *mut MOBIIndx,
    pub ncx: *mut MOBIIndx,
    pub orth: *mut MOBIIndx,
    pub infl: *mut MOBIIndx,
    pub flow: *mut MOBIPart,
    pub markup: *mut MOBIPart,
    pub resources: *mut MOBIPart,
}

// Low-level C allocation helpers.

pub unsafe fn c_alloc_bytes(slice: &[u8]) -> *mut u8 {
    unsafe {
        let size = if slice.is_empty() { 1 } else { slice.len() };
        let p = malloc(size) as *mut u8;
        if !p.is_null() && !slice.is_empty() {
            ptr::copy_nonoverlapping(slice.as_ptr(), p, slice.len());
        }
        p
    }
}

pub unsafe fn c_alloc_bytes_nul(slice: &[u8]) -> *mut c_char {
    unsafe {
        let p = malloc(slice.len() + 1) as *mut u8;
        if !p.is_null() {
            if !slice.is_empty() {
                ptr::copy_nonoverlapping(slice.as_ptr(), p, slice.len());
            }
            *p.add(slice.len()) = 0;
        }
        p as *mut c_char
    }
}

pub unsafe fn c_strdup(s: &str) -> *mut c_char {
    unsafe { c_alloc_bytes_nul(s.as_bytes()) }
}

pub unsafe fn c_alloc_val<T: Copy>(v: T) -> *mut T {
    unsafe {
        let p = malloc(std::mem::size_of::<T>()) as *mut T;
        if !p.is_null() {
            ptr::write(p, v);
        }
        p
    }
}

pub unsafe fn c_alloc_opt<T: Copy>(opt: Option<T>) -> *mut T {
    unsafe {
        match opt {
            Some(v) => c_alloc_val(v),
            None => ptr::null_mut(),
        }
    }
}

pub unsafe fn c_alloc_slice<T: Copy>(slice: &[T]) -> *mut T {
    unsafe {
        if slice.is_empty() {
            return ptr::null_mut();
        }
        let bytes = std::mem::size_of_val(slice);
        let p = malloc(bytes) as *mut T;
        if !p.is_null() {
            ptr::copy_nonoverlapping(slice.as_ptr(), p, slice.len());
        }
        p
    }
}

pub fn copy_c_buf<const N: usize>(src: &[u8], dst: &mut [c_char; N]) {
    *dst = [0; N];
    let n = src.len().min(N.saturating_sub(1));
    for (dst_byte, &b) in dst.iter_mut().zip(src.iter()).take(n) {
        if b == 0 {
            break;
        }
        *dst_byte = b as c_char;
    }
}

// Materialization & deallocation helpers.

unsafe fn free_mh(mh: *mut MOBIMobiHeader) {
    unsafe {
        if mh.is_null() {
            return;
        }
        let h = &*mh;
        free(h.header_length as *mut c_void);
        free(h.mobi_type as *mut c_void);
        free(h.text_encoding as *mut c_void);
        free(h.uid as *mut c_void);
        free(h.version as *mut c_void);
        free(h.orth_index as *mut c_void);
        free(h.infl_index as *mut c_void);
        free(h.names_index as *mut c_void);
        free(h.keys_index as *mut c_void);
        free(h.extra0_index as *mut c_void);
        free(h.extra1_index as *mut c_void);
        free(h.extra2_index as *mut c_void);
        free(h.extra3_index as *mut c_void);
        free(h.extra4_index as *mut c_void);
        free(h.extra5_index as *mut c_void);
        free(h.non_text_index as *mut c_void);
        free(h.full_name_offset as *mut c_void);
        free(h.full_name_length as *mut c_void);
        free(h.locale as *mut c_void);
        free(h.dict_input_lang as *mut c_void);
        free(h.dict_output_lang as *mut c_void);
        free(h.min_version as *mut c_void);
        free(h.image_index as *mut c_void);
        free(h.huff_rec_index as *mut c_void);
        free(h.huff_rec_count as *mut c_void);
        free(h.datp_rec_index as *mut c_void);
        free(h.datp_rec_count as *mut c_void);
        free(h.exth_flags as *mut c_void);
        free(h.unknown6 as *mut c_void);
        free(h.drm_offset as *mut c_void);
        free(h.drm_count as *mut c_void);
        free(h.drm_size as *mut c_void);
        free(h.drm_flags as *mut c_void);
        free(h.first_text_index as *mut c_void);
        free(h.last_text_index as *mut c_void);
        free(h.fdst_index as *mut c_void);
        free(h.fdst_section_count as *mut c_void);
        free(h.fcis_index as *mut c_void);
        free(h.fcis_count as *mut c_void);
        free(h.flis_index as *mut c_void);
        free(h.flis_count as *mut c_void);
        free(h.unknown10 as *mut c_void);
        free(h.unknown11 as *mut c_void);
        free(h.srcs_index as *mut c_void);
        free(h.srcs_count as *mut c_void);
        free(h.unknown12 as *mut c_void);
        free(h.unknown13 as *mut c_void);
        free(h.extra_flags as *mut c_void);
        free(h.ncx_index as *mut c_void);
        free(h.unknown14 as *mut c_void);
        free(h.fragment_index as *mut c_void);
        free(h.unknown15 as *mut c_void);
        free(h.skeleton_index as *mut c_void);
        free(h.datp_index as *mut c_void);
        free(h.unknown16 as *mut c_void);
        free(h.guide_index as *mut c_void);
        free(h.unknown17 as *mut c_void);
        free(h.unknown18 as *mut c_void);
        free(h.unknown19 as *mut c_void);
        free(h.unknown20 as *mut c_void);
        free(h.full_name as *mut c_void);
        free(mh as *mut c_void);
    }
}

unsafe fn free_eh_list(mut curr: *mut MOBIExthHeader) {
    unsafe {
        while !curr.is_null() {
            let next = (*curr).next;
            free((*curr).data);
            free(curr as *mut c_void);
            curr = next;
        }
    }
}

unsafe fn free_rec_list(mut curr: *mut MOBIPdbRecord) {
    unsafe {
        while !curr.is_null() {
            let next = (*curr).next;
            free((*curr).data as *mut c_void);
            free(curr as *mut c_void);
            curr = next;
        }
    }
}

unsafe fn free_materialized_fields(m: *mut MOBIData) {
    unsafe {
        if m.is_null() {
            return;
        }
        let next = (*m).next;
        if !next.is_null() && next != m {
            // next shares ph and rec with m — never double-free them.
            free_mh((*next).mh);
            free_eh_list((*next).eh);
            free((*next).rh as *mut c_void);
            free(next as *mut c_void);
        }
        (*m).next = ptr::null_mut();

        free_mh((*m).mh);
        (*m).mh = ptr::null_mut();

        free_eh_list((*m).eh);
        (*m).eh = ptr::null_mut();

        free_rec_list((*m).rec);
        (*m).rec = ptr::null_mut();

        free((*m).ph as *mut c_void);
        (*m).ph = ptr::null_mut();

        free((*m).rh as *mut c_void);
        (*m).rh = ptr::null_mut();
    }
}

unsafe fn alloc_ph(ph: &PdbHeader) -> *mut MOBIPdbHeader {
    unsafe {
        let mut c_ph = MOBIPdbHeader {
            name: [0; 33],
            attributes: ph.attributes,
            version: ph.version,
            ctime: ph.ctime,
            mtime: ph.mtime,
            btime: ph.btime,
            mod_num: ph.mod_num,
            appinfo_offset: ph.appinfo_offset,
            sortinfo_offset: ph.sortinfo_offset,
            r#type: [0; 5],
            creator: [0; 5],
            uid: ph.uid,
            next_rec: ph.next_rec,
            rec_count: ph.rec_count,
        };
        copy_c_buf(&ph.name_raw, &mut c_ph.name);
        copy_c_buf(&ph.db_type, &mut c_ph.r#type);
        copy_c_buf(&ph.creator, &mut c_ph.creator);
        c_alloc_val(c_ph)
    }
}

unsafe fn alloc_rh(rh: &Record0Header) -> *mut MOBIRecord0Header {
    unsafe {
        c_alloc_val(MOBIRecord0Header {
            compression_type: rh.compression_type,
            text_length: rh.text_length,
            text_record_count: rh.text_record_count,
            text_record_size: rh.text_record_size,
            encryption_type: rh.encryption_type,
            unknown1: rh.unknown1,
        })
    }
}

unsafe fn alloc_mh(mh: &MobiHeader) -> *mut MOBIMobiHeader {
    unsafe {
        let p = calloc(1, std::mem::size_of::<MOBIMobiHeader>()) as *mut MOBIMobiHeader;
        if p.is_null() {
            return ptr::null_mut();
        }
        let h = &mut *p;
        copy_c_buf(&mh.mobi_magic, &mut h.mobi_magic);
        h.header_length = c_alloc_opt(mh.header_length);
        h.mobi_type = c_alloc_opt(mh.mobi_type);
        h.text_encoding = c_alloc_opt(mh.text_encoding.map(|e| e as MOBIEncoding));
        h.uid = c_alloc_opt(mh.uid);
        h.version = c_alloc_opt(mh.version);
        h.orth_index = c_alloc_opt(mh.orth_index);
        h.infl_index = c_alloc_opt(mh.infl_index);
        h.names_index = c_alloc_opt(mh.names_index);
        h.keys_index = c_alloc_opt(mh.keys_index);
        h.extra0_index = c_alloc_opt(mh.extra0_index);
        h.extra1_index = c_alloc_opt(mh.extra1_index);
        h.extra2_index = c_alloc_opt(mh.extra2_index);
        h.extra3_index = c_alloc_opt(mh.extra3_index);
        h.extra4_index = c_alloc_opt(mh.extra4_index);
        h.extra5_index = c_alloc_opt(mh.extra5_index);
        h.non_text_index = c_alloc_opt(mh.non_text_index);
        h.full_name_offset = c_alloc_opt(mh.full_name_offset);
        h.full_name_length = c_alloc_opt(mh.full_name_length);
        h.locale = c_alloc_opt(mh.locale);
        h.dict_input_lang = c_alloc_opt(mh.dict_input_lang);
        h.dict_output_lang = c_alloc_opt(mh.dict_output_lang);
        h.min_version = c_alloc_opt(mh.min_version);
        h.image_index = c_alloc_opt(mh.image_index);
        h.huff_rec_index = c_alloc_opt(mh.huff_rec_index);
        h.huff_rec_count = c_alloc_opt(mh.huff_rec_count);
        h.datp_rec_index = c_alloc_opt(mh.datp_rec_index);
        h.datp_rec_count = c_alloc_opt(mh.datp_rec_count);
        h.exth_flags = c_alloc_opt(mh.exth_flags);
        h.unknown6 = c_alloc_opt(mh.unknown6);
        h.drm_offset = c_alloc_opt(mh.drm_offset);
        h.drm_count = c_alloc_opt(mh.drm_count);
        h.drm_size = c_alloc_opt(mh.drm_size);
        h.drm_flags = c_alloc_opt(mh.drm_flags);
        h.first_text_index = c_alloc_opt(mh.first_text_index);
        h.last_text_index = c_alloc_opt(mh.last_text_index);
        h.fdst_index = c_alloc_opt(mh.fdst_index);
        h.fdst_section_count = c_alloc_opt(mh.fdst_section_count);
        h.fcis_index = c_alloc_opt(mh.fcis_index);
        h.fcis_count = c_alloc_opt(mh.fcis_count);
        h.flis_index = c_alloc_opt(mh.flis_index);
        h.flis_count = c_alloc_opt(mh.flis_count);
        h.unknown10 = c_alloc_opt(mh.unknown10);
        h.unknown11 = c_alloc_opt(mh.unknown11);
        h.srcs_index = c_alloc_opt(mh.srcs_index);
        h.srcs_count = c_alloc_opt(mh.srcs_count);
        h.unknown12 = c_alloc_opt(mh.unknown12);
        h.unknown13 = c_alloc_opt(mh.unknown13);
        h.extra_flags = c_alloc_opt(mh.extra_flags);
        h.ncx_index = c_alloc_opt(mh.ncx_index);
        h.unknown14 = c_alloc_opt(mh.unknown14);
        h.fragment_index = c_alloc_opt(mh.fragment_index);
        h.unknown15 = c_alloc_opt(mh.unknown15);
        h.skeleton_index = c_alloc_opt(mh.skeleton_index);
        h.datp_index = c_alloc_opt(mh.datp_index);
        h.unknown16 = c_alloc_opt(mh.unknown16);
        h.guide_index = c_alloc_opt(mh.guide_index);
        h.unknown17 = c_alloc_opt(mh.unknown17);
        h.unknown18 = c_alloc_opt(mh.unknown18);
        h.unknown19 = c_alloc_opt(mh.unknown19);
        h.unknown20 = c_alloc_opt(mh.unknown20);
        h.full_name = if let Some(raw) = mh.full_name_raw.as_ref() {
            c_alloc_bytes_nul(raw)
        } else if let Some(s) = mh.full_name.as_ref() {
            c_strdup(s)
        } else {
            ptr::null_mut()
        };
        p
    }
}

unsafe fn alloc_eh_list(list: &[ExthHeader]) -> *mut MOBIExthHeader {
    unsafe {
        let mut head: *mut MOBIExthHeader = ptr::null_mut();
        let mut tail: *mut MOBIExthHeader = ptr::null_mut();
        for item in list {
            let node = calloc(1, std::mem::size_of::<MOBIExthHeader>()) as *mut MOBIExthHeader;
            if node.is_null() {
                break;
            }
            (*node).tag = item.tag;
            (*node).size = item.data.len() as u32;
            (*node).data = c_alloc_bytes(&item.data) as *mut c_void;
            (*node).next = ptr::null_mut();
            if head.is_null() {
                head = node;
            } else {
                (*tail).next = node;
            }
            tail = node;
        }
        head
    }
}

unsafe fn alloc_rec_list(list: &[PdbRecord]) -> *mut MOBIPdbRecord {
    unsafe {
        let mut head: *mut MOBIPdbRecord = ptr::null_mut();
        let mut tail: *mut MOBIPdbRecord = ptr::null_mut();
        for item in list {
            let node = calloc(1, std::mem::size_of::<MOBIPdbRecord>()) as *mut MOBIPdbRecord;
            if node.is_null() {
                break;
            }
            (*node).offset = item.offset;
            (*node).size = item.data.len();
            (*node).attributes = item.attributes;
            (*node).uid = item.uid;
            (*node).data = c_alloc_bytes(&item.data);
            (*node).next = ptr::null_mut();
            if head.is_null() {
                head = node;
            } else {
                (*tail).next = node;
            }
            tail = node;
        }
        head
    }
}

/// Access inner Rust `MobiData` stored in `c_m->internals`.
pub unsafe fn inner_ref<'a>(c_m: *const MOBIData) -> Option<&'a RustMobiData> {
    unsafe {
        if c_m.is_null() || (*c_m).internals.is_null() {
            return None;
        }
        Some(&*((*c_m).internals as *const RustMobiData))
    }
}

/// Mutably access inner Rust `MobiData` stored in `c_m->internals`.
pub unsafe fn inner_mut<'a>(c_m: *mut MOBIData) -> Option<&'a mut RustMobiData> {
    unsafe {
        if c_m.is_null() || (*c_m).internals.is_null() {
            return None;
        }
        Some(&mut *((*c_m).internals as *mut RustMobiData))
    }
}

/// Re-materialize all C-visible header/EXTH/record fields on `c_m` from `c_m->internals`.
pub unsafe fn sync_mobi_data(c_m: *mut MOBIData) {
    unsafe {
        if c_m.is_null() || (*c_m).internals.is_null() {
            return;
        }
        free_materialized_fields(c_m);
        let inner = &*((*c_m).internals as *const RustMobiData);
        (*c_m).use_kf8 = inner.use_kf8;
        (*c_m).kf8_boundary_offset = inner.kf8_boundary_offset;
        (*c_m).ph = match inner.ph.as_ref() {
            Some(ph) => alloc_ph(ph),
            None => ptr::null_mut(),
        };
        (*c_m).rh = match inner.rh.as_ref() {
            Some(rh) => alloc_rh(rh),
            None => ptr::null_mut(),
        };
        (*c_m).mh = match inner.mh.as_ref() {
            Some(mh) => alloc_mh(mh),
            None => ptr::null_mut(),
        };
        (*c_m).eh = alloc_eh_list(&inner.eh);
        (*c_m).rec = alloc_rec_list(&inner.rec);
        if let Some(sub) = inner.next.as_ref() {
            let next = calloc(1, std::mem::size_of::<MOBIData>()) as *mut MOBIData;
            if !next.is_null() {
                (*next).use_kf8 = !inner.use_kf8;
                (*next).kf8_boundary_offset = inner.kf8_boundary_offset;
                (*next).drm_key = ptr::null_mut();
                (*next).ph = (*c_m).ph;
                (*next).rec = (*c_m).rec;
                (*next).rh = match sub.rh.as_ref() {
                    Some(rh) => alloc_rh(rh),
                    None => ptr::null_mut(),
                };
                (*next).mh = match sub.mh.as_ref() {
                    Some(mh) => alloc_mh(mh),
                    None => ptr::null_mut(),
                };
                (*next).eh = alloc_eh_list(&sub.eh);
                (*next).next = c_m;
                (*next).internals = ptr::null_mut();
                (*c_m).next = next;
            }
        }
    }
}

// Rawml materialization & deallocation.

unsafe fn free_fdst(fdst: *mut MOBIFdst) {
    unsafe {
        if fdst.is_null() {
            return;
        }
        free((*fdst).fdst_section_starts as *mut c_void);
        free((*fdst).fdst_section_ends as *mut c_void);
        free(fdst as *mut c_void);
    }
}

unsafe fn free_indx(indx: *mut MOBIIndx) {
    unsafe {
        if indx.is_null() {
            return;
        }
        let count = (*indx).entries_count;
        let entries = (*indx).entries;
        if !entries.is_null() {
            for i in 0..count {
                let e = &*entries.add(i);
                free(e.label as *mut c_void);
                if !e.tags.is_null() {
                    for j in 0..e.tags_count {
                        let t = &*e.tags.add(j);
                        free(t.tagvalues as *mut c_void);
                    }
                    free(e.tags as *mut c_void);
                }
            }
            free(entries as *mut c_void);
        }
        free((*indx).orth_index_name as *mut c_void);
        // cncx_record points into MOBIData's record list — do not free.
        free(indx as *mut c_void);
    }
}

unsafe fn free_part_list(mut curr: *mut MOBIPart) {
    unsafe {
        while !curr.is_null() {
            let next = (*curr).next;
            free((*curr).data as *mut c_void);
            free(curr as *mut c_void);
            curr = next;
        }
    }
}

unsafe fn free_rawml_fields(rawml: *mut MOBIRawml) {
    unsafe {
        if rawml.is_null() {
            return;
        }
        free_fdst((*rawml).fdst);
        (*rawml).fdst = ptr::null_mut();
        free_indx((*rawml).skel);
        (*rawml).skel = ptr::null_mut();
        free_indx((*rawml).frag);
        (*rawml).frag = ptr::null_mut();
        free_indx((*rawml).guide);
        (*rawml).guide = ptr::null_mut();
        free_indx((*rawml).ncx);
        (*rawml).ncx = ptr::null_mut();
        free_indx((*rawml).orth);
        (*rawml).orth = ptr::null_mut();
        free_indx((*rawml).infl);
        (*rawml).infl = ptr::null_mut();
        free_part_list((*rawml).flow);
        (*rawml).flow = ptr::null_mut();
        free_part_list((*rawml).markup);
        (*rawml).markup = ptr::null_mut();
        free_part_list((*rawml).resources);
        (*rawml).resources = ptr::null_mut();
    }
}

unsafe fn alloc_fdst(fdst: &MobiFdst) -> *mut MOBIFdst {
    unsafe {
        let p = calloc(1, std::mem::size_of::<MOBIFdst>()) as *mut MOBIFdst;
        if p.is_null() {
            return ptr::null_mut();
        }
        (*p).fdst_section_count = fdst.fdst_section_count;
        (*p).fdst_section_starts = c_alloc_slice(&fdst.fdst_section_starts);
        (*p).fdst_section_ends = c_alloc_slice(&fdst.fdst_section_ends);
        p
    }
}

unsafe fn alloc_entry(entry: &IndexEntry) -> MOBIIndexEntry {
    unsafe {
        let label = c_alloc_bytes_nul(&entry.label);
        let tags = if entry.tags.is_empty() {
            ptr::null_mut()
        } else {
            let arr =
                calloc(entry.tags.len(), std::mem::size_of::<MOBIIndexTag>()) as *mut MOBIIndexTag;
            if !arr.is_null() {
                for (j, tag) in entry.tags.iter().enumerate() {
                    let dst = &mut *arr.add(j);
                    dst.tagid = tag.tagid;
                    dst.tagvalues_count = tag.tagvalues.len();
                    dst.tagvalues = c_alloc_slice(&tag.tagvalues);
                }
            }
            arr
        };
        MOBIIndexEntry {
            label,
            tags_count: entry.tags.len(),
            tags,
        }
    }
}

unsafe fn alloc_indx(indx: &MobiIndx) -> *mut MOBIIndx {
    unsafe {
        let p = calloc(1, std::mem::size_of::<MOBIIndx>()) as *mut MOBIIndx;
        if p.is_null() {
            return ptr::null_mut();
        }
        (*p).r#type = indx.index_type;
        (*p).entries_count = indx.entries.len();
        (*p).encoding = indx.encoding as MOBIEncoding;
        (*p).total_entries_count = indx.total_entries_count;
        (*p).ordt_offset = indx.ordt_offset;
        (*p).ligt_offset = indx.ligt_offset;
        (*p).ligt_entries_count = indx.ligt_entries_count;
        (*p).cncx_records_count = indx.cncx_records_count;
        (*p).cncx_record = ptr::null_mut();
        (*p).entries = if indx.entries.is_empty() {
            ptr::null_mut()
        } else {
            let arr = calloc(indx.entries.len(), std::mem::size_of::<MOBIIndexEntry>())
                as *mut MOBIIndexEntry;
            if !arr.is_null() {
                for (i, entry) in indx.entries.iter().enumerate() {
                    ptr::write(arr.add(i), alloc_entry(entry));
                }
            }
            arr
        };
        (*p).orth_index_name = match indx.orth_index_name.as_ref() {
            Some(name) => c_strdup(name),
            None => ptr::null_mut(),
        };
        p
    }
}

unsafe fn alloc_part_list(parts: &[MobiPart]) -> *mut MOBIPart {
    unsafe {
        let mut head: *mut MOBIPart = ptr::null_mut();
        let mut tail: *mut MOBIPart = ptr::null_mut();
        for item in parts {
            let node = calloc(1, std::mem::size_of::<MOBIPart>()) as *mut MOBIPart;
            if node.is_null() {
                break;
            }
            (*node).uid = item.uid;
            (*node).r#type = filetype_to_c(item.file_type);
            (*node).size = item.data.len();
            (*node).data = c_alloc_bytes(&item.data);
            (*node).next = ptr::null_mut();
            if head.is_null() {
                head = node;
            } else {
                (*tail).next = node;
            }
            tail = node;
        }
        head
    }
}

pub unsafe fn materialize_rawml(c_rawml: *mut MOBIRawml, rawml: &MobiRawml) {
    unsafe {
        if c_rawml.is_null() {
            return;
        }
        free_rawml_fields(c_rawml);
        (*c_rawml).version = rawml.version;
        (*c_rawml).fdst = match rawml.fdst.as_ref() {
            Some(f) => alloc_fdst(f),
            None => ptr::null_mut(),
        };
        (*c_rawml).skel = match rawml.skel.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).frag = match rawml.frag.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).guide = match rawml.guide.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).ncx = match rawml.ncx.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).orth = match rawml.orth.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).infl = match rawml.infl.as_ref() {
            Some(i) => alloc_indx(i),
            None => ptr::null_mut(),
        };
        (*c_rawml).flow = alloc_part_list(&rawml.flow);
        (*c_rawml).markup = alloc_part_list(&rawml.markup);
        (*c_rawml).resources = alloc_part_list(&rawml.resources);
    }
}

// Exported lifecycle functions matching src/mobi.h.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_init() -> *mut MOBIData {
    unsafe {
        let m = calloc(1, std::mem::size_of::<MOBIData>()) as *mut MOBIData;
        if m.is_null() {
            return ptr::null_mut();
        }
        (*m).use_kf8 = true;
        (*m).kf8_boundary_offset = MOBI_NOTSET;
        (*m).drm_key = ptr::null_mut();
        (*m).ph = ptr::null_mut();
        (*m).rh = ptr::null_mut();
        (*m).mh = ptr::null_mut();
        (*m).eh = ptr::null_mut();
        (*m).rec = ptr::null_mut();
        (*m).next = ptr::null_mut();
        (*m).internals = Box::into_raw(Box::new(RustMobiData::new())) as *mut c_void;
        m
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_free(m: *mut MOBIData) {
    unsafe {
        if m.is_null() {
            return;
        }
        free_materialized_fields(m);
        if !(*m).internals.is_null() {
            drop(Box::from_raw((*m).internals as *mut RustMobiData));
            (*m).internals = ptr::null_mut();
        }
        free(m as *mut c_void);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_init_rawml(m: *const MOBIData) -> *mut MOBIRawml {
    unsafe {
        if m.is_null() {
            return ptr::null_mut();
        }
        let rawml = calloc(1, std::mem::size_of::<MOBIRawml>()) as *mut MOBIRawml;
        if rawml.is_null() {
            return ptr::null_mut();
        }
        (*rawml).version = crate::mobi::mobi_get_fileversion(m);
        rawml
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_free_rawml(rawml: *mut MOBIRawml) {
    unsafe {
        if rawml.is_null() {
            return;
        }
        free_rawml_fields(rawml);
        free(rawml as *mut c_void);
    }
}
