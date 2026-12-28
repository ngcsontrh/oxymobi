//! MOBI DRM v1/v2 encryption and decryption ported from libmobi `encryption.c`.
//!
//! PC1 Cipher Algorithm (Pukall Cipher 1) by Alexander Pukall (1991).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::buffer::{BufferRef, MobiBuffer};
use crate::error::{MobiError, Result};
use crate::randombytes::random_bytes;
use crate::read::get_record_extrasize;
use crate::sha1::Sha1;
use crate::types::*;
use crate::util::{cp1252_to_utf8_exact, crc32, get_exthtagmeta_by_tag, get32be};

const INTERNAL_READER_KEY: &[u8; 16] =
    b"\x72\x38\x33\xb0\xb4\xf2\xe3\xca\xdf\x09\x01\xd6\xe2\xe0\x3f\x96";
const INTERNAL_READER_KEY_V1: &[u8; 16] = b"QDCVEPMU675RUBSZ";

const PIDSIZE: usize = 10;
const SERIALSIZE: usize = 16;
const SERIALLONGSIZE: usize = 40;
const KEYSIZE: usize = 16;
const COOKIESIZE: usize = 32;
const VOUCHERSIZE: usize = 48;
const VOUCHERS_COUNT_MAX: usize = 1024;
const VOUCHERS_SIZE_MIN: usize = 288;

struct Pk1 {
    si: u16,
    x1a2: u16,
    x1a0: [u16; 8],
}

impl Pk1 {
    fn new() -> Self {
        Self {
            si: 0,
            x1a2: 0,
            x1a0: [0u16; 8],
        }
    }

    fn code(&mut self, i: usize) -> u16 {
        let mut dx = self.x1a2.wrapping_add(i as u16);
        let mut ax = self.x1a0[i];
        let mut cx: u16 = 0x015a;
        let bx: u16 = 0x4e35;
        std::mem::swap(&mut ax, &mut self.si);
        std::mem::swap(&mut ax, &mut dx);
        if ax != 0 {
            ax = ax.wrapping_mul(bx);
        }
        std::mem::swap(&mut ax, &mut cx);
        if ax != 0 {
            ax = ax.wrapping_mul(self.si);
            cx = cx.wrapping_add(ax);
        }
        std::mem::swap(&mut ax, &mut self.si);
        ax = ax.wrapping_mul(bx);
        dx = dx.wrapping_add(cx);
        ax = ax.wrapping_add(1);
        self.x1a2 = dx;
        self.x1a0[i] = ax;
        ax ^ dx
    }

    fn assemble(&mut self, key: &[u8; KEYSIZE]) -> u16 {
        self.x1a0[0] = u16::from(key[0])
            .wrapping_mul(256)
            .wrapping_add(u16::from(key[1]));
        let mut inter = self.code(0);
        for i in 1..(KEYSIZE / 2) {
            self.x1a0[i] = self.x1a0[i - 1]
                ^ u16::from(key[i * 2])
                    .wrapping_mul(256)
                    .wrapping_add(u16::from(key[i * 2 + 1]));
            inter ^= self.code(i);
        }
        inter
    }
}

fn pk1_decrypt(input: &[u8], key: &[u8; KEYSIZE]) -> Vec<u8> {
    let mut key_copy = *key;
    let mut pk1 = Pk1::new();
    let mut out = Vec::with_capacity(input.len());
    for &b in input {
        let inter = pk1.assemble(&key_copy);
        let cfc = (inter >> 8) as u8;
        let cfd = (inter & 0xff) as u8;
        let c = b ^ (cfc ^ cfd);
        for k in &mut key_copy {
            *k ^= c;
        }
        out.push(c);
    }
    out
}

fn pk1_encrypt(input: &[u8], key: &[u8; KEYSIZE]) -> Vec<u8> {
    let mut key_copy = *key;
    let mut pk1 = Pk1::new();
    let mut out = Vec::with_capacity(input.len());
    for &b in input {
        let inter = pk1.assemble(&key_copy);
        let cfc = (inter >> 8) as u8;
        let cfd = (inter & 0xff) as u8;
        for k in &mut key_copy {
            *k ^= b;
        }
        out.push(b ^ (cfc ^ cfd));
    }
    out
}

struct Voucher<'a> {
    verification: u32,
    checksum: u8,
    cookie: &'a [u8],
}

fn vouchers_get(m: &MobiData) -> Vec<Voucher<'_>> {
    let Some(mh) = m.mh.as_ref() else {
        return Vec::new();
    };
    let (Some(offset), Some(count), Some(size)) = (mh.drm_offset, mh.drm_count, mh.drm_size) else {
        return Vec::new();
    };
    if offset == MOBI_NOTSET || count == 0 {
        return Vec::new();
    }
    let Some(rec) = m.rec.first() else {
        return Vec::new();
    };
    let off = offset as usize;
    let sz = size as usize;
    if off.saturating_add(sz) > rec.data.len() {
        return Vec::new();
    }
    let mut buf = BufferRef::new(&rec.data);
    if buf.set_pos(off).is_err() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let Ok(verification) = buf.get32() else {
            return Vec::new();
        };
        let Ok(_vsize) = buf.get32() else {
            return Vec::new();
        };
        let Ok(_vtype) = buf.get32() else {
            return Vec::new();
        };
        let Ok(checksum) = buf.get8() else {
            return Vec::new();
        };
        if buf.seek(3).is_err() {
            return Vec::new();
        }
        let Ok(cookie) = buf.get_slice(COOKIESIZE) else {
            return Vec::new();
        };
        out.push(Voucher {
            verification,
            checksum,
            cookie,
        });
    }
    out
}

fn drmkey_checksum(key: &[u8; KEYSIZE]) -> u8 {
    key.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

fn drm_is_expired(from: u32, to: u32) -> bool {
    if from == 0 || to == MOBI_NOTSET {
        return false;
    }
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let current_minutes = now_secs / 60;
    if current_minutes >= u64::from(u32::MAX) {
        return false;
    }
    let cm = current_minutes as u32;
    cm < from || cm > to
}

fn cookie_verify(drm_verification: u32, cookie: &[u8], key_type: u8) -> Result<()> {
    if cookie.len() < COOKIESIZE {
        return Err(MobiError::DrmKeyNotFound);
    }
    let verification = get32be(&cookie[0..4]);
    let flags = get32be(&cookie[4..8]);
    if verification == drm_verification && (flags & 0x1f) as u8 == key_type {
        let to = get32be(&cookie[24..28]);
        let from = get32be(&cookie[28..32]);
        if drm_is_expired(from, to) {
            return Err(MobiError::DrmExpired);
        }
        return Ok(());
    }
    Err(MobiError::DrmKeyNotFound)
}

fn drmkey_get_v2(pid: Option<&[u8]>, m: &MobiData) -> Result<[u8; KEYSIZE]> {
    let device_key: Option<[u8; KEYSIZE]> = pid.map(|p| {
        let mut pidkey = [0u8; KEYSIZE];
        let copy_len = p.len().min(PIDSIZE - 2);
        pidkey[..copy_len].copy_from_slice(&p[..copy_len]);
        let enc = pk1_encrypt(&pidkey, INTERNAL_READER_KEY);
        let mut out = [0u8; KEYSIZE];
        out.copy_from_slice(&enc);
        out
    });

    let vouchers = vouchers_get(m);
    let mut key_expired = false;
    for v in &vouchers {
        for (try_key, try_type) in [(device_key.as_ref(), 1u8), (Some(INTERNAL_READER_KEY), 3u8)] {
            if let Some(tk) = try_key
                && v.checksum == drmkey_checksum(tk)
            {
                let cookie = pk1_decrypt(v.cookie, tk);
                match cookie_verify(v.verification, &cookie, try_type) {
                    Ok(()) => {
                        let mut key = [0u8; KEYSIZE];
                        key.copy_from_slice(&cookie[8..8 + KEYSIZE]);
                        return Ok(key);
                    }
                    Err(MobiError::DrmExpired) => key_expired = true,
                    Err(_) => {}
                }
            }
        }
    }
    if key_expired {
        Err(MobiError::DrmExpired)
    } else {
        Err(MobiError::DrmKeyNotFound)
    }
}

fn drmkey_get_v1(m: &MobiData) -> Result<[u8; KEYSIZE]> {
    let rec = m
        .rec
        .first()
        .ok_or_else(|| MobiError::corrupt("Record 0 missing"))?;
    let mut buf = BufferRef::new(&rec.data);
    let mobi_version = m.get_fileversion();
    if mobi_version > 1 {
        let header_len =
            m.mh.as_ref()
                .and_then(|mh| mh.header_length)
                .ok_or_else(|| MobiError::corrupt("MOBI header length missing"))?
                as usize;
        let extra = if mobi_version > 2 { 12 } else { 0 };
        buf.set_pos(
            header_len
                .saturating_add(RECORD0_HEADER_LEN)
                .saturating_add(extra),
        )?;
    } else {
        buf.set_pos(14)?;
    }
    let key_enc = buf.get_slice(KEYSIZE)?;
    let dec = pk1_decrypt(key_enc, INTERNAL_READER_KEY_V1);
    let mut key = [0u8; KEYSIZE];
    key.copy_from_slice(&dec);
    Ok(key)
}

pub fn buffer_decrypt(input: &[u8], m: &MobiData) -> Result<Vec<u8>> {
    let key = m.drm.key.as_ref().ok_or(MobiError::InitFailed)?;
    Ok(pk1_decrypt(input, key))
}

fn buffer_encrypt(input: &[u8], m: &MobiData) -> Result<Vec<u8>> {
    let key = m.drm.key.as_ref().ok_or(MobiError::InitFailed)?;
    Ok(pk1_encrypt(input, key))
}

fn drmpid_checksum(pid: &[u8]) -> [u8; 2] {
    const MAP: &[u8] = b"ABCDEFGHIJKLMNPQRSTUVWXYZ123456789";
    let map_len = MAP.len() as u8;
    let mut crc = !crc32(0xffff_ffff, &pid[..PIDSIZE - 2]);
    crc ^= crc >> 16;
    let mut checksum = [0u8; 2];
    for slot in &mut checksum {
        let b = (crc & 0xff) as u8;
        let pos = (b / map_len) ^ (b % map_len);
        *slot = MAP[(pos % map_len) as usize];
        crc >>= 8;
    }
    checksum
}

fn drmpid_verify(pid: &[u8]) -> Result<()> {
    if pid.len() != PIDSIZE {
        return Err(MobiError::DrmPidInvalid);
    }
    let checksum = drmpid_checksum(pid);
    if checksum == pid[PIDSIZE - 2..PIDSIZE] {
        Ok(())
    } else {
        Err(MobiError::DrmPidInvalid)
    }
}

fn serial_verify(serial: &str) -> Result<()> {
    let len = serial.len();
    if len != SERIALSIZE && len != SERIALLONGSIZE {
        return Err(MobiError::DrmPidInvalid);
    }
    Ok(())
}

fn drmpid_from_serial(serial: &str) -> Result<[u8; PIDSIZE]> {
    serial_verify(serial)?;
    const MAP: &[u8] = b"ABCDEFGHIJKLMNPQRSTUVWXYZ123456789";
    let mut pid = [0u8; PIDSIZE];
    let mut out = [0u8; PIDSIZE - 2];
    let serial_bytes = serial.as_bytes();
    let serial_len = serial_bytes.len();
    let mut out_len = out.len();
    if serial_len == SERIALSIZE {
        out_len -= 1;
        pid[out_len] = b'*';
    }
    let crc = !crc32(0xffff_ffff, serial_bytes);
    for (i, &sb) in serial_bytes.iter().enumerate() {
        out[i % out_len] ^= sb;
    }
    for i in 0..out_len {
        let b = ((crc >> (24 - 8 * (i & 3))) & 0xff) as u8;
        out[i] ^= b;
        let pos = (out[i] >> 7) + (((out[i] >> 5) & 3) ^ (out[i] & 0x1f));
        pid[i] = MAP[pos as usize];
    }
    let chk = drmpid_checksum(&pid);
    pid[PIDSIZE - 2] = chk[0];
    pid[PIDSIZE - 1] = chk[1];
    Ok(pid)
}

fn exthdrm_get(m: &MobiData) -> Result<(Vec<u8>, Vec<u8>)> {
    let Some(meta) = m.get_exthrecord_by_tag(ExthTag::TamperKeys) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut token = Vec::new();
    let mut buf = BufferRef::new(&meta.data);
    while !buf.is_eof() {
        let Ok(exth_type) = buf.get8() else { break };
        let Ok(exth_key) = buf.get32() else { break };
        if let Some(sub) = m.get_exthrecord_by_tag_u32(exth_key)
            && !sub.data.is_empty()
        {
            if exth_type == 1 && m.is_cp1252() {
                token.extend_from_slice(&cp1252_to_utf8_exact(&sub.data));
            } else {
                token.extend_from_slice(&sub.data);
            }
        }
    }
    Ok((meta.data.clone(), token))
}

fn drmpid_from_serial_exth(m: &MobiData, serial: &str) -> Result<[u8; PIDSIZE]> {
    serial_verify(serial)?;
    let (data, token) = exthdrm_get(m)?;
    let mut message = Vec::with_capacity(serial.len() + data.len() + token.len());
    message.extend_from_slice(serial.as_bytes());
    message.extend_from_slice(&data);
    message.extend_from_slice(&token);
    let hash = Sha1::digest(&message);
    let mut val = 0u64;
    for &b in &hash[..8] {
        val = (val << 8) | u64::from(b);
    }
    const MAP: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut pid = [0u8; PIDSIZE];
    for slot in &mut pid[..8] {
        let pos = (val >> 58) as usize;
        val <<= 6;
        *slot = MAP[pos];
    }
    let chk = drmpid_checksum(&pid);
    pid[PIDSIZE - 2] = chk[0];
    pid[PIDSIZE - 1] = chk[1];
    Ok(pid)
}

fn cookie_add(m: &mut MobiData, pid: Option<&[u8]>, valid_from: u32, valid_to: u32) -> Result<()> {
    if valid_from > valid_to {
        return Err(MobiError::ParamErr);
    }
    if m.drm.cookies.len() >= VOUCHERS_COUNT_MAX {
        return Err(MobiError::ParamErr);
    }
    let pid_arr = pid.map(|p| {
        let mut a = [0u8; 8];
        let n = p.len().min(8);
        a[..n].copy_from_slice(&p[..n]);
        a
    });
    m.drm.cookies.push(DrmCookie {
        pid: pid_arr,
        valid_from,
        valid_to,
    });
    Ok(())
}

fn tamperkeys_add(m: &mut MobiData, tamperkeys: &[ExthTag]) -> Result<()> {
    if tamperkeys.is_empty() {
        return Err(MobiError::ParamErr);
    }
    let mut buf = MobiBuffer::with_len(tamperkeys.len() * 5);
    for &tk in tamperkeys {
        if m.get_exthrecord_by_tag(tk).is_none() {
            return Err(MobiError::ParamErr);
        }
        let meta = get_exthtagmeta_by_tag(tk);
        let tag_type = if meta.exth_type == ExthType::String {
            1u8
        } else {
            0u8
        };
        buf.add8(tag_type)?;
        buf.add32(tk as u32)?;
    }
    m.delete_exthrecord_by_tag(ExthTag::TamperKeys);
    m.add_exthrecord(ExthTag::TamperKeys, &buf.data)
}

pub fn voucher_add(
    m: &mut MobiData,
    serial: Option<&str>,
    valid_from: i64,
    valid_to: i64,
    tamperkeys: &[ExthTag],
) -> Result<()> {
    if !tamperkeys.is_empty() {
        let _ = tamperkeys_add(m, tamperkeys);
    }
    let pid = match serial {
        Some(s) => Some(drmpid_from_serial(s)?),
        None => None,
    };
    let mut from = 0u32;
    if valid_from > 0 && (valid_from / 60) <= i64::from(u32::MAX) {
        from = (valid_from / 60) as u32;
    }
    let mut to = MOBI_NOTSET;
    if valid_to >= 0 && (valid_to / 60) <= i64::from(u32::MAX) {
        to = (valid_to / 60) as u32;
    }
    if from != 0 && to == MOBI_NOTSET {
        to = u32::MAX - 1;
    }
    if to != MOBI_NOTSET && from == 0 {
        from = 1;
    }
    cookie_add(m, pid.as_ref().map(|p| p.as_slice()), from, to)
}

pub fn drmkey_set(m: &mut MobiData, pid: Option<&str>) -> Result<()> {
    if m.rh.is_none() {
        return Err(MobiError::InitFailed);
    }
    let mut drm_pid: Option<&[u8]> = None;
    if let Some(p) = pid {
        let pb = p.as_bytes();
        drmpid_verify(pb)?;
        if !m.is_encrypted() {
            cookie_add(m, Some(pb), 0, MOBI_NOTSET)?;
            return Ok(());
        }
        drm_pid = Some(pb);
    }
    let enc_type = m.rh.as_ref().ok_or(MobiError::InitFailed)?.encryption_type;
    if enc_type == MOBI_ENCRYPTION_V1 {
        drm_pid = None;
    }
    let key = if enc_type == MOBI_ENCRYPTION_V1 {
        drmkey_get_v1(m)?
    } else {
        drmkey_get_v2(drm_pid, m)?
    };
    m.drm.key = Some(key);
    if enc_type > 1 {
        cookie_add(m, drm_pid, 0, MOBI_NOTSET)?;
    }
    Ok(())
}

pub fn drmkey_set_serial(m: &mut MobiData, serial: &str) -> Result<()> {
    serial_verify(serial)?;
    let device_pid = drmpid_from_serial(serial)?;
    let device_pid_str = std::str::from_utf8(&device_pid).map_err(|_| MobiError::DrmPidInvalid)?;
    let res = drmkey_set(m, Some(device_pid_str));
    if res.is_ok() {
        return Ok(());
    }
    let is_expired = matches!(res, Err(MobiError::DrmExpired));
    match res {
        Err(MobiError::DrmPidInvalid | MobiError::DrmExpired | MobiError::DrmKeyNotFound) => {}
        other => return other,
    }
    let book_pid = drmpid_from_serial_exth(m, serial)?;
    let book_pid_str = std::str::from_utf8(&book_pid).map_err(|_| MobiError::DrmPidInvalid)?;
    match drmkey_set(m, Some(book_pid_str)) {
        Ok(()) => Ok(()),
        Err(e) => {
            if is_expired {
                Err(MobiError::DrmExpired)
            } else {
                Err(e)
            }
        }
    }
}

pub fn drmkey_delete(m: &mut MobiData) {
    m.drm.key = None;
    m.drm.cookies.clear();
}

fn drm_set(m: &mut MobiData, encryption_type: u16) -> Result<()> {
    let rh = m.rh.as_mut().ok_or(MobiError::InitFailed)?;
    rh.encryption_type = encryption_type;
    if encryption_type == MOBI_ENCRYPTION_V2 {
        let mh =
            m.mh.as_mut()
                .ok_or_else(|| MobiError::corrupt("MOBI header missing"))?;
        let cookies_count = m.drm.cookies.len();
        let drm_size = (cookies_count * VOUCHERSIZE).max(VOUCHERS_SIZE_MIN) as u32;
        mh.drm_size = Some(drm_size);
        mh.drm_offset = Some(MOBI_NOTSET);
        mh.drm_flags = Some(2048);
        mh.drm_count = Some(cookies_count as u32);
    }
    Ok(())
}

fn drm_unset(m: &mut MobiData) {
    if m.rh.as_ref().map(|r| r.encryption_type) == Some(MOBI_ENCRYPTION_V2)
        && let Some(mh) = m.mh.as_mut()
    {
        if mh.drm_offset.is_some() {
            mh.drm_offset = Some(MOBI_NOTSET);
        }
        if mh.drm_size.is_some() {
            mh.drm_size = Some(0);
        }
        if mh.drm_count.is_some() {
            mh.drm_count = Some(0);
        }
        if mh.drm_flags.is_some() {
            mh.drm_flags = Some(0);
        }
    }
    if let Some(rh) = m.rh.as_mut() {
        rh.encryption_type = MOBI_ENCRYPTION_NONE;
    }
    drmkey_delete(m);
}

fn drm_records(m: &mut MobiData, is_decryption: bool) -> Result<()> {
    let text_rec_index = if is_decryption {
        1
    } else {
        if m.rh.as_ref().map(|r| r.text_record_count).unwrap_or(0) == 0 {
            return Err(MobiError::corrupt("Text records not found"));
        }
        1 + m.get_kf8offset()
    };
    let text_rec_count = usize::from(m.rh.as_ref().map(|r| r.text_record_count).unwrap_or(0));
    let compression_type = m.rh.as_ref().map(|r| r.compression_type).unwrap_or(0);
    let mut extra_flags = m.mh.as_ref().and_then(|mh| mh.extra_flags).unwrap_or(0);
    if compression_type != MOBI_COMPRESSION_HUFFCDIC {
        extra_flags &= 0xfffe;
    }
    for i in 0..text_rec_count {
        let rec_idx = text_rec_index + i;
        if rec_idx >= m.rec.len() {
            break;
        }
        let extra_size = if extra_flags != 0 {
            let ex = get_record_extrasize(&m.rec[rec_idx].data, extra_flags)?;
            if ex >= m.rec[rec_idx].data.len() {
                return Err(MobiError::corrupt("Extra size exceeds record length"));
            }
            ex
        } else {
            0
        };
        let proc_len = m.rec[rec_idx].data.len() - extra_size;
        let transformed = if is_decryption {
            buffer_decrypt(&m.rec[rec_idx].data[..proc_len], m)?
        } else {
            buffer_encrypt(&m.rec[rec_idx].data[..proc_len], m)?
        };
        m.rec[rec_idx].data[..proc_len].copy_from_slice(&transformed);
    }
    Ok(())
}

pub fn drm_decrypt(m: &mut MobiData) -> Result<()> {
    if !m.is_encrypted() {
        return Ok(());
    }
    if m.rh.as_ref().map(|r| r.text_record_count).unwrap_or(0) == 0 {
        return Ok(());
    }
    if !m.has_drmkey() {
        drmkey_set(m, None)?;
    }
    drm_records(m, true)?;
    drm_unset(m);
    Ok(())
}

pub fn drm_encrypt(m: &mut MobiData) -> Result<()> {
    let encryption_type = if m.get_fileversion() < 4 || m.eh.is_empty() {
        MOBI_ENCRYPTION_V1
    } else {
        MOBI_ENCRYPTION_V2
    };
    if !m.has_drmkey() {
        let mut key = [0u8; KEYSIZE];
        random_bytes(&mut key)?;
        m.drm.key = Some(key);
    }
    if encryption_type == MOBI_ENCRYPTION_V2 && !m.has_drmcookies() {
        cookie_add(m, None, 0, MOBI_NOTSET)?;
    }
    drm_records(m, false)?;
    drm_set(m, encryption_type)
}

fn voucher_serialize(buf: &mut MobiBuffer, key: &[u8; KEYSIZE], cookie: &DrmCookie) -> Result<()> {
    let (pidkey, flags) = if let Some(pid) = cookie.pid {
        let mut pk = [0u8; KEYSIZE];
        pk[..8].copy_from_slice(&pid);
        let enc = pk1_encrypt(&pk, INTERNAL_READER_KEY);
        let mut out = [0u8; KEYSIZE];
        out.copy_from_slice(&enc);
        (out, 0x841u32)
    } else {
        (*INTERNAL_READER_KEY, 0x43u32)
    };
    let pidkey_checksum = drmkey_checksum(&pidkey);
    let verification = 0x43u32;

    buf.add32(verification)?;
    buf.add32(VOUCHERSIZE as u32)?;
    buf.add32(1)?;
    buf.add8(pidkey_checksum)?;
    buf.add_zeros(3)?;

    let cookie_start = buf.offset;
    buf.add32(verification)?;
    buf.add32(flags)?;
    buf.add_raw(key)?;
    buf.add32(cookie.valid_to)?;
    buf.add32(cookie.valid_from)?;
    let encrypted = pk1_encrypt(&buf.data[cookie_start..cookie_start + COOKIESIZE], &pidkey);
    buf.data[cookie_start..cookie_start + COOKIESIZE].copy_from_slice(&encrypted);
    Ok(())
}

pub fn drm_serialize_v2(buf: &mut MobiBuffer, m: &MobiData) -> Result<()> {
    let drm_off =
        m.mh.as_ref()
            .and_then(|mh| mh.drm_offset)
            .ok_or(MobiError::InitFailed)? as usize;
    let key = m.drm.key.as_ref().ok_or(MobiError::InitFailed)?;
    let saved = buf.offset;
    buf.set_pos(drm_off)?;
    for c in &m.drm.cookies {
        voucher_serialize(buf, key, c)?;
    }
    let min_count = VOUCHERS_SIZE_MIN / VOUCHERSIZE;
    if m.drm.cookies.len() < min_count {
        buf.add_zeros((min_count - m.drm.cookies.len()) * VOUCHERSIZE)?;
    }
    buf.set_pos(saved)?;
    Ok(())
}

pub fn drm_serialize_v1(buf: &mut MobiBuffer, m: &MobiData) -> Result<()> {
    let saved = buf.offset;
    let mobi_version = m.get_fileversion();
    if mobi_version > 1 {
        let header_len =
            m.mh.as_ref()
                .and_then(|mh| mh.header_length)
                .ok_or_else(|| MobiError::corrupt("MOBI header length missing"))?
                as usize;
        let extra = if mobi_version > 2 { 12 } else { 0 };
        buf.set_pos(
            header_len
                .saturating_add(RECORD0_HEADER_LEN)
                .saturating_add(extra),
        )?;
    } else {
        buf.set_pos(14)?;
    }
    let key = m.drm.key.as_ref().ok_or(MobiError::InitFailed)?;
    let key_offset = buf.offset;
    buf.add_raw(key)?;
    buf.add_zeros(1)?;
    let meta_offset = buf.offset;
    buf.add8(1)?; // key type: simple
    buf.add_zeros(1)?;
    buf.add_zeros(32)?;

    let enc_key = pk1_encrypt(
        &buf.data[key_offset..key_offset + KEYSIZE + 1],
        INTERNAL_READER_KEY_V1,
    );
    buf.data[key_offset..key_offset + KEYSIZE + 1].copy_from_slice(&enc_key);
    let enc_meta = pk1_encrypt(&buf.data[meta_offset..meta_offset + 34], key);
    buf.data[meta_offset..meta_offset + 34].copy_from_slice(&enc_meta);

    buf.set_pos(saved)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pk1_roundtrip() {
        let key = *b"0123456789abcdef";
        let plain = b"Hello Mobipocket DRM PC1 cipher test!";
        let enc = pk1_encrypt(plain, &key);
        assert_ne!(&enc, plain);
        let dec = pk1_decrypt(&enc, &key);
        assert_eq!(&dec, plain);
    }

    #[test]
    fn test_serial_pid_verify() {
        let pid = drmpid_from_serial("B001XXXXXXXXXXXX").unwrap();
        assert_eq!(pid[7], b'*');
        assert!(drmpid_verify(&pid).is_ok());
    }
}
