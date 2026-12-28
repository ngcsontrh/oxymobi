//! C ABI / API exports matching `src/mobi.h` from `bfabiszewski/libmobi`.
//!
//! # Safety
//! Exported `extern "C"` functions require callers to uphold the pointer validity,
//! NUL-termination, buffer-length, and ownership contracts documented in `src/mobi.h`.

#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_long, c_void};
use std::ptr;
use std::slice;
use std::sync::{Mutex, OnceLock};

use crate::error::MobiError;
use crate::memory::{
    FILE, MOBI_DATA_CORRUPT, MOBI_INIT_FAILED, MOBI_MALLOC_FAILED, MOBI_PARAM_ERR, MOBI_RET,
    MOBI_SUCCESS, MOBI_WRITE_FAILED, MOBIData, MOBIExthHeader, MOBIExthMeta, MOBIExthTag,
    MOBIFileMeta, MOBIFiletype, MOBIIndexEntry, MOBIPart, MOBIPdbRecord, MOBIRawml, c_alloc_bytes,
    c_strdup, c_time_t, copy_c_buf, ferror, filetype_from_c, filetype_to_c, fread, fwrite,
    inner_mut, inner_ref, localtime, materialize_rawml, sync_mobi_data, tm,
};
use crate::parse_rawml::{parse_rawml, parse_rawml_opt};
use crate::read::{get_record_extrasize, get_record_mb_extrasize, load_bytes_with_opt};
use crate::types::{
    CMET_MAGIC, EPOCH_MAC_DIFF, ExthTag, ExthType, MOBI_HEADER_V2_SIZE, MOBI_HEADER_V3_SIZE,
    MOBI_HEADER_V4_SIZE, MOBI_HEADER_V5_SIZE, MOBI_NOTSET, MobiData as RustMobiData, SRCS_MAGIC,
};
use crate::util::{
    base32_decode, decode_audio_resource, decode_exthvalue, decode_font_resource,
    decode_video_resource, get_exthtagmeta_by_tag, get_filemeta_by_type, get_locale_number,
    get_locale_string,
};
use crate::write::write_to_vec;

static VERSION_CSTR: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

fn ret_code(res: Result<(), MobiError>) -> MOBI_RET {
    match res {
        Ok(()) => MOBI_SUCCESS,
        Err(e) => e.code(),
    }
}

unsafe fn cstr_to_str<'a>(p: *const c_char) -> Option<&'a str> {
    unsafe {
        if p.is_null() {
            return None;
        }
        CStr::from_ptr(p).to_str().ok()
    }
}

unsafe fn cstr_to_bytes<'a>(p: *const c_char) -> Option<&'a [u8]> {
    unsafe {
        if p.is_null() {
            return None;
        }
        Some(CStr::from_ptr(p).to_bytes())
    }
}

unsafe fn opt_string_to_c(opt: Option<String>) -> *mut c_char {
    unsafe {
        match opt {
            Some(s) => c_strdup(&s),
            None => ptr::null_mut(),
        }
    }
}

// Version, load, save, hybrid switching

#[unsafe(no_mangle)]
pub extern "C" fn mobi_version() -> *const c_char {
    VERSION_CSTR.as_ptr() as *const c_char
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_load_file(m: *mut MOBIData, file: *mut FILE) -> MOBI_RET {
    unsafe {
        if m.is_null() || (*m).internals.is_null() {
            return MOBI_INIT_FAILED;
        }
        if file.is_null() {
            return MOBI_PARAM_ERR;
        }
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let n = fread(chunk.as_mut_ptr() as *mut c_void, 1, chunk.len(), file);
            if n > 0 {
                bytes.extend_from_slice(&chunk[..n]);
            }
            if n < chunk.len() {
                if ferror(file) != 0 {
                    return MOBI_DATA_CORRUPT;
                }
                break;
            }
        }
        let use_kf8 = (*m).use_kf8;
        match load_bytes_with_opt(&bytes, use_kf8) {
            Ok(loaded) => {
                if let Some(inner) = inner_mut(m) {
                    *inner = loaded;
                }
                sync_mobi_data(m);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_load_filename(m: *mut MOBIData, path: *const c_char) -> MOBI_RET {
    unsafe {
        if m.is_null() || (*m).internals.is_null() {
            return MOBI_INIT_FAILED;
        }
        if path.is_null() {
            return MOBI_PARAM_ERR;
        }
        let bytes = match cstr_to_bytes(path) {
            Some(b) => b,
            None => return MOBI_PARAM_ERR,
        };
        #[cfg(unix)]
        let path_buf = {
            use std::os::unix::ffi::OsStrExt;
            std::path::PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
        };
        #[cfg(not(unix))]
        let path_buf = match std::str::from_utf8(bytes) {
            Ok(s) => std::path::PathBuf::from(s),
            Err(_) => return MOBI_PARAM_ERR,
        };
        let data = match std::fs::read(&path_buf) {
            Ok(d) => d,
            Err(_) => return crate::memory::MOBI_FILE_NOT_FOUND,
        };
        let use_kf8 = (*m).use_kf8;
        match load_bytes_with_opt(&data, use_kf8) {
            Ok(loaded) => {
                if let Some(inner) = inner_mut(m) {
                    *inner = loaded;
                }
                sync_mobi_data(m);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_write_file(file: *mut FILE, m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        if file.is_null() || m.is_null() {
            return MOBI_PARAM_ERR;
        }
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let bytes = match write_to_vec(inner) {
            Ok(b) => b,
            Err(e) => return e.code(),
        };
        let written = fwrite(bytes.as_ptr() as *const c_void, 1, bytes.len(), file);
        if written != bytes.len() {
            return MOBI_WRITE_FAILED;
        }
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_load_buffer(
    m: *mut MOBIData,
    data: *const u8,
    len: usize,
) -> MOBI_RET {
    unsafe {
        if m.is_null() || (*m).internals.is_null() {
            return MOBI_INIT_FAILED;
        }
        if data.is_null() || len == 0 {
            return MOBI_PARAM_ERR;
        }
        let bytes = slice::from_raw_parts(data, len);
        let use_kf8 = (*m).use_kf8;
        match load_bytes_with_opt(bytes, use_kf8) {
            Ok(loaded) => {
                if let Some(inner) = inner_mut(m) {
                    *inner = loaded;
                }
                sync_mobi_data(m);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_write_buffer(
    m: *mut MOBIData,
    out_data: *mut *mut u8,
    out_len: *mut usize,
) -> MOBI_RET {
    unsafe {
        if out_data.is_null() || out_len.is_null() {
            return MOBI_PARAM_ERR;
        }
        *out_data = ptr::null_mut();
        *out_len = 0;
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let bytes = match write_to_vec(inner) {
            Ok(b) => b,
            Err(e) => return e.code(),
        };
        let buf = c_alloc_bytes(&bytes);
        if buf.is_null() {
            return MOBI_MALLOC_FAILED;
        }
        *out_data = buf;
        *out_len = bytes.len();
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_free_buffer(ptr: *mut c_void) {
    unsafe {
        if !ptr.is_null() {
            crate::memory::free(ptr);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_parse_kf7(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        if m.is_null() {
            return MOBI_INIT_FAILED;
        }
        (*m).use_kf8 = false;
        if let Some(inner) = inner_mut(m) {
            inner.parse_kf7();
        }
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_parse_kf8(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        if m.is_null() {
            return MOBI_INIT_FAILED;
        }
        (*m).use_kf8 = true;
        if let Some(inner) = inner_mut(m) {
            inner.parse_kf8();
        }
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_remove_hybrid_part(m: *mut MOBIData, remove_kf8: bool) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let res = inner.remove_hybrid_part(remove_kf8);
        if res.is_ok() {
            sync_mobi_data(m);
        }
        ret_code(res)
    }
}

// RAWML & resources

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_parse_rawml(rawml: *mut MOBIRawml, m: *const MOBIData) -> MOBI_RET {
    unsafe {
        if rawml.is_null() {
            return MOBI_INIT_FAILED;
        }
        let Some(inner) = inner_ref(m) else {
            return MOBI_INIT_FAILED;
        };
        match parse_rawml(inner) {
            Ok(parsed) => {
                materialize_rawml(rawml, &parsed);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_parse_rawml_opt(
    rawml: *mut MOBIRawml,
    m: *const MOBIData,
    parse_toc: bool,
    parse_dict: bool,
    reconstruct: bool,
) -> MOBI_RET {
    unsafe {
        if rawml.is_null() {
            return MOBI_INIT_FAILED;
        }
        let Some(inner) = inner_ref(m) else {
            return MOBI_INIT_FAILED;
        };
        match parse_rawml_opt(inner, parse_toc, parse_dict, reconstruct) {
            Ok(parsed) => {
                materialize_rawml(rawml, &parsed);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_rawml(
    m: *const MOBIData,
    text: *mut c_char,
    len: *mut usize,
) -> MOBI_RET {
    unsafe {
        if text.is_null() || len.is_null() {
            return MOBI_PARAM_ERR;
        }
        let Some(inner) = inner_ref(m) else {
            return MOBI_INIT_FAILED;
        };
        let declared = inner
            .rh
            .as_ref()
            .map(|r| r.text_length as usize)
            .unwrap_or(0);
        if declared > *len {
            return MOBI_PARAM_ERR;
        }
        let out = match inner.get_rawml() {
            Ok(v) => v,
            Err(e) => return e.code(),
        };
        if out.len() > *len {
            return MOBI_PARAM_ERR;
        }
        if !out.is_empty() {
            ptr::copy_nonoverlapping(out.as_ptr(), text as *mut u8, out.len());
        }
        if out.len() < *len {
            *(text as *mut u8).add(out.len()) = 0;
        }
        *len = out.len();
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_dump_rawml(m: *const MOBIData, file: *mut FILE) -> MOBI_RET {
    unsafe {
        if file.is_null() {
            return crate::memory::MOBI_FILE_NOT_FOUND;
        }
        let Some(inner) = inner_ref(m) else {
            return MOBI_INIT_FAILED;
        };
        let out = match inner.get_rawml() {
            Ok(v) => v,
            Err(e) => return e.code(),
        };
        let written = fwrite(out.as_ptr() as *const c_void, 1, out.len(), file);
        if written != out.len() {
            return MOBI_WRITE_FAILED;
        }
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_decode_font_resource(
    decoded_font: *mut *mut u8,
    decoded_size: *mut usize,
    part: *mut MOBIPart,
) -> MOBI_RET {
    unsafe {
        if decoded_font.is_null()
            || decoded_size.is_null()
            || part.is_null()
            || (*part).data.is_null()
        {
            return MOBI_PARAM_ERR;
        }
        let input = slice::from_raw_parts((*part).data, (*part).size);
        match decode_font_resource(input) {
            Ok((bytes, ft)) => {
                *decoded_font = c_alloc_bytes(&bytes);
                *decoded_size = bytes.len();
                (*part).r#type = filetype_to_c(ft);
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_decode_audio_resource(
    decoded_resource: *mut *mut u8,
    decoded_size: *mut usize,
    part: *mut MOBIPart,
) -> MOBI_RET {
    unsafe {
        if decoded_resource.is_null()
            || decoded_size.is_null()
            || part.is_null()
            || (*part).data.is_null()
        {
            return MOBI_PARAM_ERR;
        }
        let input = slice::from_raw_parts((*part).data, (*part).size);
        match decode_audio_resource(input) {
            Ok(bytes) => {
                *decoded_resource = c_alloc_bytes(&bytes);
                *decoded_size = bytes.len();
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_decode_video_resource(
    decoded_resource: *mut *mut u8,
    decoded_size: *mut usize,
    part: *mut MOBIPart,
) -> MOBI_RET {
    unsafe {
        if decoded_resource.is_null()
            || decoded_size.is_null()
            || part.is_null()
            || (*part).data.is_null()
        {
            return MOBI_PARAM_ERR;
        }
        let input = slice::from_raw_parts((*part).data, (*part).size);
        match decode_video_resource(input) {
            Ok(bytes) => {
                *decoded_resource = c_alloc_bytes(&bytes);
                *decoded_size = bytes.len();
                MOBI_SUCCESS
            }
            Err(e) => e.code(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_embedded_source(
    data: *mut *mut u8,
    size: *mut usize,
    m: *const MOBIData,
) -> MOBI_RET {
    unsafe {
        if data.is_null() || size.is_null() || m.is_null() {
            return MOBI_PARAM_ERR;
        }
        *data = ptr::null_mut();
        *size = 0;
        let mh = if mobi_is_hybrid(m) && (*m).use_kf8 {
            if (*m).next.is_null() {
                return MOBI_SUCCESS;
            }
            (*(*m).next).mh
        } else {
            (*m).mh
        };
        if mh.is_null() || (*mh).srcs_index.is_null() || (*mh).srcs_count.is_null() {
            return MOBI_SUCCESS;
        }
        let idx = *(*mh).srcs_index;
        let cnt = *(*mh).srcs_count;
        if idx == MOBI_NOTSET || cnt == 0 {
            return MOBI_SUCCESS;
        }
        let rec = mobi_get_record_by_seqnumber(m, idx as usize);
        if rec.is_null() || (*rec).data.is_null() {
            return MOBI_SUCCESS;
        }
        const ARCHIVE_OFFSET: usize = 16;
        if (*rec).size <= ARCHIVE_OFFSET {
            return MOBI_DATA_CORRUPT;
        }
        let rec_bytes = slice::from_raw_parts((*rec).data, (*rec).size);
        if !rec_bytes.starts_with(SRCS_MAGIC) {
            return MOBI_DATA_CORRUPT;
        }
        *data = (*rec).data.add(ARCHIVE_OFFSET);
        *size = (*rec).size - ARCHIVE_OFFSET;
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_embedded_log(
    data: *mut *mut u8,
    size: *mut usize,
    m: *const MOBIData,
) -> MOBI_RET {
    unsafe {
        if data.is_null() || size.is_null() || m.is_null() {
            return MOBI_PARAM_ERR;
        }
        *data = ptr::null_mut();
        *size = 0;
        let mh = if mobi_is_hybrid(m) && (*m).use_kf8 {
            if (*m).next.is_null() {
                return MOBI_SUCCESS;
            }
            (*(*m).next).mh
        } else {
            (*m).mh
        };
        if mh.is_null() || (*mh).srcs_index.is_null() || (*mh).srcs_count.is_null() {
            return MOBI_SUCCESS;
        }
        let idx = *(*mh).srcs_index;
        let cnt = *(*mh).srcs_count;
        if idx == MOBI_NOTSET || cnt < 2 {
            return MOBI_SUCCESS;
        }
        let rec = mobi_get_record_by_seqnumber(m, idx as usize + 1);
        if rec.is_null() || (*rec).data.is_null() {
            return MOBI_SUCCESS;
        }
        const LOG_OFFSET: usize = 12;
        if (*rec).size <= LOG_OFFSET {
            return MOBI_DATA_CORRUPT;
        }
        let rec_bytes = slice::from_raw_parts((*rec).data, (*rec).size);
        if !rec_bytes.starts_with(CMET_MAGIC) {
            return MOBI_DATA_CORRUPT;
        }
        let log_len =
            u32::from_be_bytes([rec_bytes[8], rec_bytes[9], rec_bytes[10], rec_bytes[11]]) as usize;
        if log_len > (*rec).size - LOG_OFFSET {
            return MOBI_DATA_CORRUPT;
        }
        *data = (*rec).data.add(LOG_OFFSET);
        *size = log_len;
        MOBI_SUCCESS
    }
}

// Linked-list record / part lookups

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_record_by_uid(
    m: *const MOBIData,
    uid: usize,
) -> *mut MOBIPdbRecord {
    unsafe {
        if m.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*m).rec;
        while !curr.is_null() {
            if (*curr).uid as usize == uid {
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_record_by_seqnumber(
    m: *const MOBIData,
    num: usize,
) -> *mut MOBIPdbRecord {
    unsafe {
        if m.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*m).rec;
        let mut i = 0usize;
        while !curr.is_null() {
            if i == num {
                return curr;
            }
            i += 1;
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_flow_by_uid(
    rawml: *const MOBIRawml,
    uid: usize,
) -> *mut MOBIPart {
    unsafe {
        if rawml.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*rawml).flow;
        while !curr.is_null() {
            if (*curr).uid == uid {
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_flow_by_fid(
    rawml: *const MOBIRawml,
    fid: *const c_char,
) -> *mut MOBIPart {
    unsafe {
        let Some(fid_str) = cstr_to_str(fid) else {
            return ptr::null_mut();
        };
        let mut part_id = 0u32;
        if base32_decode(&mut part_id, fid_str).is_err() {
            return ptr::null_mut();
        }
        mobi_get_flow_by_uid(rawml, part_id as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_resource_by_uid(
    rawml: *const MOBIRawml,
    uid: usize,
) -> *mut MOBIPart {
    unsafe {
        if rawml.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*rawml).resources;
        while !curr.is_null() {
            if (*curr).uid == uid {
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_resource_by_fid(
    rawml: *const MOBIRawml,
    fid: *const c_char,
) -> *mut MOBIPart {
    unsafe {
        let Some(fid_str) = cstr_to_str(fid) else {
            return ptr::null_mut();
        };
        let mut part_id = 0u32;
        if base32_decode(&mut part_id, fid_str).is_err() {
            return ptr::null_mut();
        }
        mobi_get_resource_by_uid(rawml, part_id as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_part_by_uid(
    rawml: *const MOBIRawml,
    uid: usize,
) -> *mut MOBIPart {
    unsafe {
        if rawml.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*rawml).markup;
        while !curr.is_null() {
            if (*curr).uid == uid {
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

// Header & EXTH queries/mutations

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_fullname(
    m: *const MOBIData,
    fullname: *mut c_char,
    len: usize,
) -> MOBI_RET {
    unsafe {
        if fullname.is_null() || len == 0 {
            return MOBI_PARAM_ERR;
        }
        *fullname = 0;
        let Some(inner) = inner_ref(m) else {
            return MOBI_INIT_FAILED;
        };
        let Some(s) = inner.get_fullname(len) else {
            return MOBI_INIT_FAILED;
        };
        let bytes = s.as_bytes();
        let copy_len = bytes.len().min(len);
        if copy_len > 0 {
            ptr::copy_nonoverlapping(bytes.as_ptr(), fullname as *mut u8, copy_len);
        }
        *(fullname as *mut u8).add(copy_len.min(len.saturating_sub(1))) = 0;
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_first_resource_record(m: *const MOBIData) -> usize {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::get_first_resource_record)
            .unwrap_or(MOBI_NOTSET as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_text_maxsize(m: *const MOBIData) -> usize {
    unsafe {
        inner_ref(m)
            .and_then(RustMobiData::get_text_maxsize)
            .unwrap_or(MOBI_NOTSET as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_textrecord_maxsize(m: *const MOBIData) -> u16 {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::get_textrecord_maxsize)
            .unwrap_or(4096)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_kf8offset(m: *const MOBIData) -> usize {
    unsafe { inner_ref(m).map(RustMobiData::get_kf8offset).unwrap_or(0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_kf8boundary_seqnumber(m: *const MOBIData) -> usize {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::get_kf8boundary_seqnumber)
            .unwrap_or(MOBI_NOTSET as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_record_extrasize(
    record: *const MOBIPdbRecord,
    flags: u16,
) -> usize {
    unsafe {
        if record.is_null() || (*record).data.is_null() {
            return 0;
        }
        let data = slice::from_raw_parts((*record).data, (*record).size);
        get_record_extrasize(data, flags).unwrap_or(MOBI_NOTSET as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_record_mb_extrasize(
    record: *const MOBIPdbRecord,
    flags: u16,
) -> usize {
    unsafe {
        if record.is_null() || (*record).data.is_null() {
            return 0;
        }
        let data = slice::from_raw_parts((*record).data, (*record).size);
        get_record_mb_extrasize(data, flags).unwrap_or(0)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_fileversion(m: *const MOBIData) -> usize {
    unsafe {
        if m.is_null() || (*m).ph.is_null() {
            return MOBI_NOTSET as usize;
        }
        // Works directly on C structs so m->next (where internals is NULL) is supported.
        let ph = &*(*m).ph;
        let is_book = ph.r#type[..4]
            == [
                b'B' as c_char,
                b'O' as c_char,
                b'O' as c_char,
                b'K' as c_char,
            ];
        let is_mobi = ph.creator[..4]
            == [
                b'M' as c_char,
                b'O' as c_char,
                b'B' as c_char,
                b'I' as c_char,
            ];
        let mut version = 1usize;
        if is_book && is_mobi && !(*m).mh.is_null() {
            let mh = &*(*m).mh;
            if !mh.header_length.is_null() {
                let header_length = *mh.header_length;
                if header_length < MOBI_HEADER_V2_SIZE {
                    version = 2;
                } else if !mh.version.is_null() {
                    let v = *mh.version;
                    if v > 1 {
                        if (v > 2 && header_length < MOBI_HEADER_V3_SIZE)
                            || (v > 3 && header_length < MOBI_HEADER_V4_SIZE)
                            || (v > 5 && header_length < MOBI_HEADER_V5_SIZE)
                        {
                            return MOBI_NOTSET as usize;
                        }
                        version = v as usize;
                    }
                }
            }
        }
        version
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_fdst_record_number(m: *const MOBIData) -> usize {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::get_fdst_record_number)
            .unwrap_or(MOBI_NOTSET as usize)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_exthrecord_by_tag(
    m: *const MOBIData,
    tag: MOBIExthTag,
) -> *mut MOBIExthHeader {
    unsafe {
        if m.is_null() {
            return ptr::null_mut();
        }
        let mut curr = (*m).eh;
        while !curr.is_null() {
            if (*curr).tag == tag {
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_next_exthrecord_by_tag(
    m: *const MOBIData,
    tag: MOBIExthTag,
    start: *mut *mut MOBIExthHeader,
) -> *mut MOBIExthHeader {
    unsafe {
        if m.is_null() || (*m).eh.is_null() || start.is_null() {
            return ptr::null_mut();
        }
        let mut curr = if !(*start).is_null() {
            let s = *start;
            *start = ptr::null_mut();
            s
        } else {
            (*m).eh
        };
        while !curr.is_null() {
            if (*curr).tag == tag {
                *start = (*curr).next;
                return curr;
            }
            curr = (*curr).next;
        }
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_delete_exthrecord_by_tag(
    m: *mut MOBIData,
    tag: MOBIExthTag,
) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        inner.delete_exthrecord_by_tag_u32(tag);
        sync_mobi_data(m);
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_add_exthrecord(
    m: *mut MOBIData,
    tag: MOBIExthTag,
    size: u32,
    value: *const c_void,
) -> MOBI_RET {
    unsafe {
        if size == 0 || value.is_null() {
            return MOBI_PARAM_ERR;
        }
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let is_numeric_u32 = ExthTag::from_u32(tag)
            .map(|t| get_exthtagmeta_by_tag(t).exth_type == ExthType::Numeric)
            .unwrap_or(false)
            && size == 4;
        let res = if is_numeric_u32 {
            // Match libmobi util.c: numeric EXTH values are passed in host endianness.
            let val = ptr::read_unaligned(value as *const u32);
            inner.add_exthrecord_raw(tag, &val.to_be_bytes())
        } else {
            let bytes = slice::from_raw_parts(value as *const u8, size as usize);
            inner.add_exthrecord_raw(tag, bytes)
        };
        if res.is_ok() {
            sync_mobi_data(m);
        }
        ret_code(res)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mobi_get_exthtagmeta_by_tag(tag: MOBIExthTag) -> MOBIExthMeta {
    static NAME_CACHE: OnceLock<Mutex<HashMap<u32, &'static CString>>> = OnceLock::new();
    let Some(tag_enum) = ExthTag::from_u32(tag) else {
        return MOBIExthMeta {
            tag: 0,
            r#type: 0,
            name: ptr::null_mut(),
        };
    };
    let meta = get_exthtagmeta_by_tag(tag_enum);
    let cache = NAME_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let c_ptr = {
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.entry(tag).or_insert_with(|| {
            let cs = CString::new(meta.name).unwrap_or_default();
            Box::leak(Box::new(cs))
        });
        entry.as_ptr() as *mut c_char
    };
    MOBIExthMeta {
        tag,
        r#type: meta.exth_type as i32,
        name: c_ptr,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mobi_get_filemeta_by_type(file_type: MOBIFiletype) -> MOBIFileMeta {
    let meta = get_filemeta_by_type(filetype_from_c(file_type));
    let mut out = MOBIFileMeta {
        r#type: filetype_to_c(meta.file_type),
        extension: [0; 5],
        mime_type: [0; 30],
    };
    copy_c_buf(meta.extension.as_bytes(), &mut out.extension);
    copy_c_buf(meta.mime_type.as_bytes(), &mut out.mime_type);
    out
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_decode_exthvalue(data: *const u8, size: usize) -> u32 {
    unsafe {
        if data.is_null() || size == 0 {
            return 0;
        }
        decode_exthvalue(slice::from_raw_parts(data, size))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_decode_exthstring(
    m: *const MOBIData,
    data: *const u8,
    size: usize,
) -> *mut c_char {
    unsafe {
        if data.is_null() || size == 0 {
            return ptr::null_mut();
        }
        let Some(inner) = inner_ref(m) else {
            return ptr::null_mut();
        };
        let bytes = slice::from_raw_parts(data, size);
        opt_string_to_c(inner.decode_exthstring(bytes))
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::useless_conversion)]
pub unsafe extern "C" fn mobi_pdbtime_to_time(pdb_time: c_long) -> *mut tm {
    unsafe {
        let mut t: i64 = i64::from(pdb_time);
        const UNIX1996: i64 = 820_454_400;
        if t < UNIX1996 && t > 0 {
            t = (t as u32).swap_bytes() as i64;
        }
        const MACTIME_FLAG: i64 = 1i64 << 31;
        if (t & MACTIME_FLAG) != 0 {
            t -= EPOCH_MAC_DIFF as i64;
        }
        let tt = t as c_time_t;
        localtime(&tt)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mobi_get_locale_string(locale: u32) -> *const c_char {
    static LOCALE_CACHE: OnceLock<Mutex<HashMap<u32, &'static CString>>> = OnceLock::new();
    let Some(s) = get_locale_string(locale) else {
        return ptr::null();
    };
    let cache = LOCALE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.entry(locale).or_insert_with(|| {
        let cs = CString::new(s).unwrap_or_default();
        Box::leak(Box::new(cs))
    });
    entry.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_locale_number(locale_string: *const c_char) -> usize {
    unsafe {
        let Some(s) = cstr_to_str(locale_string) else {
            return 0;
        };
        get_locale_number(s)
    }
}

unsafe fn get_orth_tag_value(entry: *const MOBIIndexEntry, tag_id: usize) -> u32 {
    unsafe {
        if entry.is_null() || (*entry).tags.is_null() {
            return MOBI_NOTSET;
        }
        let e = &*entry;
        for i in 0..e.tags_count {
            let t = &*e.tags.add(i);
            if t.tagid == tag_id && !t.tagvalues.is_null() && t.tagvalues_count > 0 {
                return *t.tagvalues;
            }
        }
        MOBI_NOTSET
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_orth_entry_offset(entry: *const MOBIIndexEntry) -> u32 {
    unsafe {
        // INDX_TAGID_ORTH_POSITION = 1
        get_orth_tag_value(entry, 1)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_get_orth_entry_length(entry: *const MOBIIndexEntry) -> u32 {
    unsafe {
        // INDX_TAGID_ORTH_LENGTH = 2
        get_orth_tag_value(entry, 2)
    }
}

// Predicates

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_mobiheader(m: *const MOBIData) -> bool {
    unsafe { !m.is_null() && !(*m).mh.is_null() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_fdst(m: *const MOBIData) -> bool {
    unsafe { inner_ref(m).map(RustMobiData::exists_fdst).unwrap_or(false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_skel_indx(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::exists_skel_indx)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_frag_indx(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::exists_frag_indx)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_guide_indx(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::exists_guide_indx)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_ncx(m: *const MOBIData) -> bool {
    unsafe { inner_ref(m).map(RustMobiData::exists_ncx).unwrap_or(false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_orth(m: *const MOBIData) -> bool {
    unsafe { inner_ref(m).map(RustMobiData::exists_orth).unwrap_or(false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_exists_infl(m: *const MOBIData) -> bool {
    unsafe { inner_ref(m).map(RustMobiData::exists_infl).unwrap_or(false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_hybrid(m: *const MOBIData) -> bool {
    unsafe { !m.is_null() && (*m).kf8_boundary_offset != MOBI_NOTSET && !(*m).next.is_null() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_encrypted(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::is_encrypted)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_mobipocket(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::is_mobipocket)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_dictionary(m: *const MOBIData) -> bool {
    unsafe {
        inner_ref(m)
            .map(RustMobiData::is_dictionary)
            .unwrap_or(false)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_kf8(m: *const MOBIData) -> bool {
    unsafe {
        let v = mobi_get_fileversion(m);
        v != MOBI_NOTSET as usize && v >= 8
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_replica(m: *const MOBIData) -> bool {
    unsafe { inner_ref(m).map(RustMobiData::is_replica).unwrap_or(false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_is_rawml_kf8(rawml: *const MOBIRawml) -> bool {
    unsafe { !rawml.is_null() && (*rawml).version != MOBI_NOTSET as usize && (*rawml).version >= 8 }
}

// Metadata functions (52 exports)

macro_rules! meta_get {
    ($c_name:ident, $method:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $c_name(m: *const MOBIData) -> *mut c_char {
            unsafe {
                match inner_ref(m) {
                    Some(inner) => opt_string_to_c(inner.$method()),
                    None => ptr::null_mut(),
                }
            }
        }
    };
}

macro_rules! meta_set_add {
    ($c_name:ident, $method:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $c_name(m: *mut MOBIData, val: *const c_char) -> MOBI_RET {
            unsafe {
                let Some(s) = cstr_to_str(val) else {
                    return MOBI_PARAM_ERR;
                };
                let Some(inner) = inner_mut(m) else {
                    return MOBI_INIT_FAILED;
                };
                let res = inner.$method(s);
                if res.is_ok() {
                    sync_mobi_data(m);
                }
                ret_code(res)
            }
        }
    };
}

macro_rules! meta_del {
    ($c_name:ident, $method:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $c_name(m: *mut MOBIData) -> MOBI_RET {
            unsafe {
                let Some(inner) = inner_mut(m) else {
                    return MOBI_INIT_FAILED;
                };
                inner.$method();
                sync_mobi_data(m);
                MOBI_SUCCESS
            }
        }
    };
}

meta_get!(mobi_meta_get_title, meta_get_title);
meta_get!(mobi_meta_get_author, meta_get_author);
meta_get!(mobi_meta_get_publisher, meta_get_publisher);
meta_get!(mobi_meta_get_imprint, meta_get_imprint);
meta_get!(mobi_meta_get_description, meta_get_description);
meta_get!(mobi_meta_get_isbn, meta_get_isbn);
meta_get!(mobi_meta_get_subject, meta_get_subject);
meta_get!(mobi_meta_get_publishdate, meta_get_publishdate);
meta_get!(mobi_meta_get_review, meta_get_review);
meta_get!(mobi_meta_get_contributor, meta_get_contributor);
meta_get!(mobi_meta_get_copyright, meta_get_copyright);
meta_get!(mobi_meta_get_asin, meta_get_asin);
meta_get!(mobi_meta_get_language, meta_get_language);

meta_set_add!(mobi_meta_set_title, meta_set_title);
meta_set_add!(mobi_meta_add_title, meta_add_title);
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_meta_delete_title(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let res = inner.meta_delete_title();
        if res.is_ok() {
            sync_mobi_data(m);
        }
        ret_code(res)
    }
}

meta_set_add!(mobi_meta_set_author, meta_set_author);
meta_set_add!(mobi_meta_add_author, meta_add_author);
meta_del!(mobi_meta_delete_author, meta_delete_author);

meta_set_add!(mobi_meta_set_publisher, meta_set_publisher);
meta_set_add!(mobi_meta_add_publisher, meta_add_publisher);
meta_del!(mobi_meta_delete_publisher, meta_delete_publisher);

meta_set_add!(mobi_meta_set_imprint, meta_set_imprint);
meta_set_add!(mobi_meta_add_imprint, meta_add_imprint);
meta_del!(mobi_meta_delete_imprint, meta_delete_imprint);

meta_set_add!(mobi_meta_set_description, meta_set_description);
meta_set_add!(mobi_meta_add_description, meta_add_description);
meta_del!(mobi_meta_delete_description, meta_delete_description);

meta_set_add!(mobi_meta_set_isbn, meta_set_isbn);
meta_set_add!(mobi_meta_add_isbn, meta_add_isbn);
meta_del!(mobi_meta_delete_isbn, meta_delete_isbn);

meta_set_add!(mobi_meta_set_subject, meta_set_subject);
meta_set_add!(mobi_meta_add_subject, meta_add_subject);
meta_del!(mobi_meta_delete_subject, meta_delete_subject);

meta_set_add!(mobi_meta_set_publishdate, meta_set_publishdate);
meta_set_add!(mobi_meta_add_publishdate, meta_add_publishdate);
meta_del!(mobi_meta_delete_publishdate, meta_delete_publishdate);

meta_set_add!(mobi_meta_set_review, meta_set_review);
meta_set_add!(mobi_meta_add_review, meta_add_review);
meta_del!(mobi_meta_delete_review, meta_delete_review);

meta_set_add!(mobi_meta_set_contributor, meta_set_contributor);
meta_set_add!(mobi_meta_add_contributor, meta_add_contributor);
meta_del!(mobi_meta_delete_contributor, meta_delete_contributor);

meta_set_add!(mobi_meta_set_copyright, meta_set_copyright);
meta_set_add!(mobi_meta_add_copyright, meta_add_copyright);
meta_del!(mobi_meta_delete_copyright, meta_delete_copyright);

meta_set_add!(mobi_meta_set_asin, meta_set_asin);
meta_set_add!(mobi_meta_add_asin, meta_add_asin);
meta_del!(mobi_meta_delete_asin, meta_delete_asin);

meta_set_add!(mobi_meta_set_language, meta_set_language);
meta_set_add!(mobi_meta_add_language, meta_add_language);
meta_del!(mobi_meta_delete_language, meta_delete_language);

// DRM functions (6 exports)

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_drm_setkey(m: *mut MOBIData, pid: *const c_char) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let pid_opt = if pid.is_null() {
            None
        } else {
            match cstr_to_str(pid) {
                Some(s) => Some(s),
                None => return MOBI_PARAM_ERR,
            }
        };
        ret_code(inner.drm_setkey(pid_opt))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_drm_setkey_serial(
    m: *mut MOBIData,
    serial: *const c_char,
) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let Some(s) = cstr_to_str(serial) else {
            return MOBI_PARAM_ERR;
        };
        ret_code(inner.drm_setkey_serial(s))
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::useless_conversion)]
pub unsafe extern "C" fn mobi_drm_addvoucher(
    m: *mut MOBIData,
    serial: *const c_char,
    valid_from: c_time_t,
    valid_to: c_time_t,
    tamperkeys: *const MOBIExthTag,
    tamperkeys_count: usize,
) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let serial_opt = if serial.is_null() {
            None
        } else {
            match cstr_to_str(serial) {
                Some(s) => Some(s),
                None => return MOBI_PARAM_ERR,
            }
        };
        let mut keys = Vec::new();
        if !tamperkeys.is_null() && tamperkeys_count > 0 {
            for &raw_tag in slice::from_raw_parts(tamperkeys, tamperkeys_count) {
                if let Some(tag) = ExthTag::from_u32(raw_tag) {
                    keys.push(tag);
                }
            }
        }
        ret_code(inner.drm_addvoucher(
            serial_opt,
            i64::from(valid_from),
            i64::from(valid_to),
            &keys,
        ))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_drm_delkey(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        inner.drm_delkey();
        MOBI_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_drm_decrypt(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let res = inner.drm_decrypt();
        if res.is_ok() {
            sync_mobi_data(m);
        }
        ret_code(res)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mobi_drm_encrypt(m: *mut MOBIData) -> MOBI_RET {
    unsafe {
        let Some(inner) = inner_mut(m) else {
            return MOBI_INIT_FAILED;
        };
        let res = inner.drm_encrypt();
        if res.is_ok() {
            sync_mobi_data(m);
        }
        ret_code(res)
    }
}
