//! Reading and parsing of MOBI documents ported from libmobi `read.c`.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::buffer::BufferRef;
use crate::compression::HuffCdic;
use crate::error::{MobiError, Result};
use crate::types::*;

const MOBI_EXTH_MAXCNT: usize = 1024;

/// Load a MOBI document from a filesystem path.
pub fn load_filename(path: impl AsRef<Path>) -> Result<MobiData> {
    let mut file = File::open(path)?;
    load_reader(&mut file)
}

/// Load a MOBI document from any `Read` stream.
pub fn load_reader<R: Read>(reader: &mut R) -> Result<MobiData> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    load_bytes(&bytes)
}

/// Load a MOBI document from an in-memory byte slice.
pub fn load_bytes(bytes: &[u8]) -> Result<MobiData> {
    load_bytes_with_opt(bytes, true)
}

/// Load a MOBI document from an in-memory byte slice, choosing KF8 or KF7 for hybrid files.
pub fn load_bytes_with_opt(bytes: &[u8], use_kf8: bool) -> Result<MobiData> {
    let mut m = MobiData::new();
    m.use_kf8 = use_kf8;
    let mut buf = BufferRef::new(bytes);

    let ph = load_pdbheader(&mut buf)?;
    if &ph.db_type != b"BOOK" && &ph.db_type != b"TEXt" {
        return Err(MobiError::FileUnsupported);
    }
    if ph.rec_count == 0 {
        return Err(MobiError::corrupt("No records found"));
    }

    let rec_count = usize::from(ph.rec_count);
    let mut recs = load_reclist(&mut buf, rec_count)?;
    load_recdata(&mut recs, bytes)?;

    m.ph = Some(ph);
    m.rec = recs;

    parse_record0(&mut m, 0)?;

    if m.rh.as_ref().map(|r| r.encryption_type) == Some(MOBI_ENCRYPTION_V1) {
        let _ = crate::encryption::drmkey_set(&mut m, None);
    }

    // If EXTH is loaded, check for hybrid KF7/KF8 boundary record
    if !m.eh.is_empty() {
        let boundary = m.get_kf8boundary_seqnumber();
        if boundary != MOBI_NOTSET as usize && boundary < u32::MAX as usize {
            m.kf8_boundary_offset = boundary as u32;
            let mut sub = Box::new(MobiSubData::default());
            parse_record0_into(&m, boundary + 1, &mut sub)?;
            m.next = Some(sub);
            if m.use_kf8 {
                m.swap_mobidata();
            }
        }
    }

    Ok(m)
}

pub fn load_pdbheader(buf: &mut BufferRef<'_>) -> Result<PdbHeader> {
    if buf.remaining() < PALMDB_HEADER_LEN {
        return Err(MobiError::corrupt("PDB header too short"));
    }
    let name_slice = buf.get_slice(PALMDB_NAME_SIZE_MAX)?;
    let mut name_raw = [0u8; 32];
    name_raw.copy_from_slice(name_slice);
    let nul = name_raw.iter().position(|&b| b == 0).unwrap_or(32);
    let name = String::from_utf8_lossy(&name_raw[..nul]).into_owned();

    let attributes = buf.get16()?;
    let version = buf.get16()?;
    let ctime = buf.get32()?;
    let mtime = buf.get32()?;
    let btime = buf.get32()?;
    let mod_num = buf.get32()?;
    let appinfo_offset = buf.get32()?;
    let sortinfo_offset = buf.get32()?;
    let type_slice = buf.get_slice(4)?;
    let mut db_type = [0u8; 4];
    db_type.copy_from_slice(type_slice);
    let creator_slice = buf.get_slice(4)?;
    let mut creator = [0u8; 4];
    creator.copy_from_slice(creator_slice);
    let uid = buf.get32()?;
    let next_rec = buf.get32()?;
    let rec_count = buf.get16()?;

    Ok(PdbHeader {
        name,
        name_raw,
        attributes,
        version,
        ctime,
        mtime,
        btime,
        mod_num,
        appinfo_offset,
        sortinfo_offset,
        db_type,
        creator,
        uid,
        next_rec,
        rec_count,
    })
}

pub fn load_reclist(buf: &mut BufferRef<'_>, rec_count: usize) -> Result<Vec<PdbRecord>> {
    let mut recs = Vec::with_capacity(rec_count);
    for _ in 0..rec_count {
        if buf.remaining() < PALMDB_RECORD_INFO_SIZE {
            return Err(MobiError::corrupt("PDB record list truncated"));
        }
        let offset = buf.get32()?;
        let attributes = buf.get8()?;
        let h = buf.get8()?;
        let l = buf.get16()?;
        let uid = (u32::from(h) << 16) | u32::from(l);
        recs.push(PdbRecord {
            offset,
            attributes,
            uid,
            data: Vec::new(),
        });
    }
    Ok(recs)
}

fn load_recdata(recs: &mut [PdbRecord], file_bytes: &[u8]) -> Result<()> {
    let total_len = file_bytes.len();
    for i in 0..recs.len() {
        let start = recs[i].offset as usize;
        let end = if i + 1 < recs.len() {
            recs[i + 1].offset as usize
        } else {
            total_len
        };
        if start > end || end > total_len {
            return Err(MobiError::corrupt(format!(
                "Invalid record offset range [{start}..{end}] for file length {total_len}"
            )));
        }
        if i + 1 == recs.len() && end == start {
            return Err(MobiError::corrupt("Last record has zero size"));
        }
        recs[i].data = file_bytes[start..end].to_vec();
    }
    Ok(())
}

pub fn parse_record0(m: &mut MobiData, seqnumber: usize) -> Result<()> {
    let record0 = m
        .get_record_by_seqnumber(seqnumber)
        .ok_or_else(|| MobiError::corrupt("Record 0 not loaded"))?
        .data
        .clone();
    let is_mobi = m.is_mobipocket();
    let (rh, mh, eh) = parse_record0_data(&record0, is_mobi)?;
    m.rh = Some(rh);
    m.mh = mh;
    m.eh = eh;
    Ok(())
}

fn parse_record0_into(m: &MobiData, seqnumber: usize, dst: &mut MobiSubData) -> Result<()> {
    let record0 = &m
        .get_record_by_seqnumber(seqnumber)
        .ok_or_else(|| MobiError::corrupt("KF8 Record 0 not loaded"))?
        .data;
    let (rh, mh, eh) = parse_record0_data(record0, m.is_mobipocket())?;
    dst.rh = Some(rh);
    dst.mh = mh;
    dst.eh = eh;
    Ok(())
}

fn parse_record0_data(
    data: &[u8],
    is_mobipocket: bool,
) -> Result<(Record0Header, Option<MobiHeader>, Vec<ExthHeader>)> {
    if data.len() < RECORD0_HEADER_LEN {
        return Err(MobiError::corrupt("Record 0 too short"));
    }
    let mut buf = BufferRef::new(data);
    let compression = buf.get16()?;
    buf.seek(2)?; // unused 2 bytes
    if compression != MOBI_COMPRESSION_NONE
        && compression != MOBI_COMPRESSION_PALMDOC
        && compression != MOBI_COMPRESSION_HUFFCDIC
    {
        return Err(MobiError::corrupt("Wrong record0 compression header"));
    }
    let rh = Record0Header {
        compression_type: compression,
        text_length: buf.get32()?,
        text_record_count: buf.get16()?,
        text_record_size: buf.get16()?,
        encryption_type: buf.get16()?,
        unknown1: buf.get16()?,
    };
    let mut mh = None;
    let mut eh = Vec::new();
    if is_mobipocket && let Ok(parsed_mh) = parse_mobiheader(&mut buf) {
        if let Ok(parsed_eh) = parse_extheader(&mut buf) {
            eh = parsed_eh;
        }
        mh = Some(parsed_mh);
    }
    Ok((rh, mh, eh))
}

pub fn parse_mobiheader(buf: &mut BufferRef<'_>) -> Result<MobiHeader> {
    let mut mh = MobiHeader::default();
    let magic_slice = buf.get_slice(4)?;
    mh.mobi_magic.copy_from_slice(magic_slice);
    let header_len_val = buf.get32().ok();
    let Some(header_len) = header_len_val else {
        return Err(MobiError::corrupt("MOBI header not found"));
    };
    if mh.mobi_magic != MOBI_MAGIC {
        return Err(MobiError::corrupt("MOBI header not found"));
    }
    mh.header_length = header_len_val;
    let header_length = match header_len {
        0 => 24,
        v => v,
    };
    let full_data = buf.data;
    let left_length = (header_length as usize)
        .saturating_add(buf.offset)
        .saturating_sub(8);
    let limit = full_data.len().min(left_length);
    let mut hbuf = BufferRef::new(&full_data[..limit]);
    hbuf.offset = buf.offset;

    mh.mobi_type = hbuf.get32().ok();
    if let Ok(enc) = hbuf.get32() {
        if enc == 1252 {
            mh.text_encoding = Some(Encoding::Cp1252);
        } else if enc == 65001 {
            mh.text_encoding = Some(Encoding::Utf8);
        }
    }
    mh.uid = hbuf.get32().ok();
    mh.version = hbuf.get32().ok();
    let is_kf8 = header_length >= MOBI_HEADER_V7_SIZE && mh.version == Some(8);

    mh.orth_index = hbuf.get32().ok();
    mh.infl_index = hbuf.get32().ok();
    mh.names_index = hbuf.get32().ok();
    mh.keys_index = hbuf.get32().ok();
    mh.extra0_index = hbuf.get32().ok();
    mh.extra1_index = hbuf.get32().ok();
    mh.extra2_index = hbuf.get32().ok();
    mh.extra3_index = hbuf.get32().ok();
    mh.extra4_index = hbuf.get32().ok();
    mh.extra5_index = hbuf.get32().ok();
    mh.non_text_index = hbuf.get32().ok();
    mh.full_name_offset = hbuf.get32().ok();
    mh.full_name_length = hbuf.get32().ok();
    mh.locale = hbuf.get32().ok();
    mh.dict_input_lang = hbuf.get32().ok();
    mh.dict_output_lang = hbuf.get32().ok();
    mh.min_version = hbuf.get32().ok();
    mh.image_index = hbuf.get32().ok();
    mh.huff_rec_index = hbuf.get32().ok();
    mh.huff_rec_count = hbuf.get32().ok();
    mh.datp_rec_index = hbuf.get32().ok();
    mh.datp_rec_count = hbuf.get32().ok();
    mh.exth_flags = hbuf.get32().ok();
    let _ = hbuf.seek(32); // 32 unknown bytes
    mh.unknown6 = hbuf.get32().ok();
    mh.drm_offset = hbuf.get32().ok();
    mh.drm_count = hbuf.get32().ok();
    mh.drm_size = hbuf.get32().ok();
    mh.drm_flags = hbuf.get32().ok();
    let _ = hbuf.seek(8); // 8 unknown bytes
    if is_kf8 {
        mh.fdst_index = hbuf.get32().ok();
    } else {
        mh.first_text_index = hbuf.get16().ok();
        mh.last_text_index = hbuf.get16().ok();
    }
    mh.fdst_section_count = hbuf.get32().ok();
    mh.fcis_index = hbuf.get32().ok();
    mh.fcis_count = hbuf.get32().ok();
    mh.flis_index = hbuf.get32().ok();
    mh.flis_count = hbuf.get32().ok();
    mh.unknown10 = hbuf.get32().ok();
    mh.unknown11 = hbuf.get32().ok();
    mh.srcs_index = hbuf.get32().ok();
    mh.srcs_count = hbuf.get32().ok();
    mh.unknown12 = hbuf.get32().ok();
    mh.unknown13 = hbuf.get32().ok();
    let _ = hbuf.seek(2); // 2 byte fill
    mh.extra_flags = hbuf.get16().ok();
    mh.ncx_index = hbuf.get32().ok();
    if is_kf8 {
        mh.fragment_index = hbuf.get32().ok();
        mh.skeleton_index = hbuf.get32().ok();
    } else {
        mh.unknown14 = hbuf.get32().ok();
        mh.unknown15 = hbuf.get32().ok();
    }
    mh.datp_index = hbuf.get32().ok();
    if is_kf8 {
        mh.guide_index = hbuf.get32().ok();
    } else {
        mh.unknown16 = hbuf.get32().ok();
    }
    mh.unknown17 = hbuf.get32().ok();
    mh.unknown18 = hbuf.get32().ok();
    mh.unknown19 = hbuf.get32().ok();
    mh.unknown20 = hbuf.get32().ok();

    buf.offset = limit;

    // Extract full name stored at full_name_offset
    if let (Some(fn_off), Some(fn_len)) = (mh.full_name_offset, mh.full_name_length) {
        let len = (fn_len as usize).min(MOBI_TITLE_SIZEMAX);
        let off = fn_off as usize;
        if let Some(end) = off.checked_add(len) {
            if end <= full_data.len() {
                let raw = &full_data[off..end];
                mh.full_name_raw = Some(raw.to_vec());
                let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                mh.full_name = Some(String::from_utf8_lossy(&raw[..nul]).into_owned());
            } else {
                mh.full_name_raw = Some(Vec::new());
                mh.full_name = Some(String::new());
            }
        }
    }

    Ok(mh)
}

pub fn parse_extheader(buf: &mut BufferRef<'_>) -> Result<Vec<ExthHeader>> {
    const HEADER_LENGTH: usize = 12;
    if buf.remaining() < HEADER_LENGTH {
        return Err(MobiError::corrupt("EXTH header too short"));
    }
    let magic = buf.get_slice(4)?;
    let raw_len = buf.get32()? as usize;
    let rec_count = buf.get32()? as usize;
    if magic != EXTH_MAGIC
        || raw_len < HEADER_LENGTH
        || rec_count == 0
        || rec_count > MOBI_EXTH_MAXCNT
    {
        return Err(MobiError::corrupt("EXTH sanity check failed"));
    }
    let exth_length = raw_len - HEADER_LENGTH;
    let end = buf
        .offset
        .checked_add(exth_length)
        .ok_or_else(|| MobiError::corrupt("EXTH length overflow"))?;
    if end > buf.data.len() {
        return Err(MobiError::corrupt("EXTH header extends beyond record 0"));
    }
    let mut ebuf = BufferRef::new(&buf.data[..end]);
    ebuf.offset = buf.offset;

    let mut headers = Vec::with_capacity(rec_count.min(64));
    for _ in 0..rec_count {
        if ebuf.remaining() < 8 {
            return Err(MobiError::corrupt("EXTH record truncated"));
        }
        let tag = ebuf.get32()?;
        let rec_len = ebuf.get32()? as usize;
        if rec_len < 8 {
            return Err(MobiError::corrupt("EXTH record length < 8"));
        }
        let size = rec_len - 8;
        if size == 0 {
            continue;
        }
        let data = ebuf.get_slice(size)?.to_vec();
        headers.push(ExthHeader { tag, data });
    }
    buf.offset = end;
    Ok(headers)
}

/// Calculate the size of extra trailing bytes at the end of a text record.
pub fn get_record_extrasize(data: &[u8], flags: u16) -> Result<usize> {
    if data.is_empty() {
        return Ok(0);
    }
    let mut extra_size: usize = 0;
    let mut buf = BufferRef::new(data);
    buf.set_pos(data.len() - 1)?;
    for bit in (1..=15).rev() {
        if (flags & (1 << bit)) != 0 {
            let (size, len) = buf.get_varlen_dec()?;
            let size = size as usize;
            let skip = size
                .checked_sub(len)
                .ok_or_else(|| MobiError::corrupt("Invalid trailing extra varlen"))?;
            buf.seek(-(skip as isize))?;
            extra_size = extra_size
                .checked_add(size)
                .ok_or_else(|| MobiError::corrupt("Extra size overflow"))?;
        }
    }
    if (flags & 1) != 0 {
        let b = buf.get8()?;
        extra_size = extra_size
            .checked_add(usize::from(b & 0x03) + 1)
            .ok_or_else(|| MobiError::corrupt("Extra size overflow"))?;
    }
    Ok(extra_size)
}

/// Calculate the size of the multibyte extra section (bit 0) at the end of a text record.
pub fn get_record_mb_extrasize(data: &[u8], flags: u16) -> Result<usize> {
    if (flags & 1) == 0 || data.is_empty() {
        return Ok(0);
    }
    let mut buf = BufferRef::new(data);
    buf.set_pos(data.len() - 1)?;
    for bit in (1..=15).rev() {
        if (flags & (1 << bit)) != 0 {
            let (size, len) = buf.get_varlen_dec()?;
            let size = size as usize;
            let skip = size
                .checked_sub(len)
                .ok_or_else(|| MobiError::corrupt("Invalid trailing extra varlen"))?;
            buf.seek(-(skip as isize))?;
        }
    }
    let b = buf.get8()?;
    Ok(usize::from(b & 0x03) + 1)
}

/// Parse HUFF and CDIC records into a `HuffCdic` decoder.
pub fn parse_huffdic(m: &MobiData) -> Result<HuffCdic> {
    let offset = m.get_kf8offset();
    let mh =
        m.mh.as_ref()
            .ok_or_else(|| MobiError::corrupt("MOBI header missing for HUFF/CDIC"))?;
    let huff_rec_index =
        mh.huff_rec_index
            .ok_or_else(|| MobiError::corrupt("huff_rec_index missing"))? as usize
            + offset;
    let huff_rec_count =
        mh.huff_rec_count
            .ok_or_else(|| MobiError::corrupt("huff_rec_count missing"))? as usize;
    if !(2..=HUFF_RECORD_MAXCNT).contains(&huff_rec_count) {
        return Err(MobiError::corrupt("Invalid HUFF record count"));
    }
    let huff_rec = m
        .get_record_by_seqnumber(huff_rec_index)
        .ok_or_else(|| MobiError::corrupt("HUFF record not found"))?;
    let mut huffcdic = HuffCdic::new();
    huffcdic.parse_huff(&huff_rec.data)?;

    // Parse CDIC records with full bounds validation matching libmobi's mobi_parse_cdic
    let mut cdic_symbols = Vec::with_capacity(huff_rec_count - 1);
    for i in 0..(huff_rec_count - 1) {
        let rec = m
            .get_record_by_seqnumber(huff_rec_index + 1 + i)
            .ok_or_else(|| MobiError::corrupt("CDIC record not found"))?;
        let data = &rec.data;
        if data.len() < CDIC_HEADER_LEN {
            return Err(MobiError::corrupt("CDIC record too short"));
        }
        let mut buf = BufferRef::new(data);
        if !buf.match_magic(CDIC_MAGIC) {
            return Err(MobiError::corrupt("CDIC magic not found"));
        }
        buf.seek(4)?;
        let header_length = buf.get32()? as usize;
        if header_length < CDIC_HEADER_LEN {
            return Err(MobiError::corrupt("CDIC header length too small"));
        }
        let index_count = buf.get32()? as usize;
        let code_length = buf.get32()? as usize;
        if huffcdic.code_length != 0 && huffcdic.code_length != code_length {
            return Err(MobiError::corrupt("CDIC code length mismatch"));
        }
        if huffcdic.index_count != 0 && huffcdic.index_count != index_count {
            return Err(MobiError::corrupt("CDIC index count mismatch"));
        }
        if code_length == 0 || code_length > HUFF_CODELEN_MAX {
            return Err(MobiError::corrupt("CDIC code length out of range"));
        }
        if index_count == 0 || index_count > (1usize << HUFF_CODELEN_MAX) * CDIC_RECORD_MAXCNT {
            return Err(MobiError::corrupt("CDIC index count out of range"));
        }
        huffcdic.code_length = code_length;
        huffcdic.index_count = index_count;
        if i == 0 {
            huffcdic.symbol_offsets = Vec::with_capacity(index_count.min(4096));
        }
        let mut read_count = index_count.saturating_sub(huffcdic.index_read);
        if (read_count >> code_length) != 0 {
            read_count = 1usize << code_length;
        }
        if buf.offset + read_count * 2 > buf.maxlen() {
            return Err(MobiError::corrupt("CDIC indices data too short"));
        }
        for _ in 0..read_count {
            let sym_off = buf.get16()?;
            let sym_pos = usize::from(sym_off) + CDIC_HEADER_LEN;
            if sym_pos + 2 > data.len() {
                return Err(MobiError::corrupt("CDIC offset beyond buffer"));
            }
            let sym_len =
                (usize::from(data[sym_pos]) << 8 | usize::from(data[sym_pos + 1])) & 0x7fff;
            if sym_pos + 2 + sym_len > data.len() {
                return Err(MobiError::corrupt("CDIC symbol beyond buffer"));
            }
            huffcdic.symbol_offsets.push(sym_off);
            huffcdic.index_read += 1;
        }
        cdic_symbols.push(data[CDIC_HEADER_LEN..].to_vec());
    }
    if huffcdic.index_count != huffcdic.index_read {
        return Err(MobiError::corrupt("CDIC read index count mismatch"));
    }
    huffcdic.symbols = cdic_symbols;
    Ok(huffcdic)
}

/// Parse FDST record into `MobiFdst`.
pub fn parse_fdst(m: &MobiData) -> Result<MobiFdst> {
    let fdst_rec_num = m.get_fdst_record_number();
    if fdst_rec_num == MOBI_NOTSET as usize {
        return Err(MobiError::corrupt("FDST record number not set"));
    }
    let rec = m
        .get_record_by_seqnumber(fdst_rec_num)
        .ok_or_else(|| MobiError::corrupt("FDST record not found"))?;
    let mut buf = BufferRef::new(&rec.data);
    let magic = buf.get_slice(4)?;
    let data_offset = buf.get32()? as usize;
    let section_count = buf.get32()? as usize;
    let expected_count =
        m.mh.as_ref()
            .and_then(|mh| mh.fdst_section_count)
            .unwrap_or(0) as usize;
    if magic != FDST_MAGIC
        || section_count <= 1
        || section_count != expected_count
        || data_offset != 12
    {
        return Err(MobiError::corrupt("Invalid FDST header"));
    }
    let needed = section_count
        .checked_mul(8)
        .ok_or_else(|| MobiError::corrupt("FDST section count overflow"))?;
    if buf.remaining() < needed {
        return Err(MobiError::corrupt("FDST record too short"));
    }
    let mut starts = Vec::with_capacity(section_count);
    let mut ends = Vec::with_capacity(section_count);
    for _ in 0..section_count {
        starts.push(buf.get32()?);
        ends.push(buf.get32()?);
    }
    Ok(MobiFdst {
        fdst_section_count: section_count,
        fdst_section_starts: starts,
        fdst_section_ends: ends,
    })
}
