//! INDX, TAGX, IDXT, ORDT, CNCX, and inflection parsing ported from libmobi `index.c`.

use crate::buffer::BufferRef;
use crate::error::{MobiError, Result};
use crate::structure::MobiTrie;
use crate::types::*;
use crate::util::{bitcount, cp1252_to_utf8, ligature_to_cp1252, ligature_to_utf16};

pub const INDX_TAG_GUIDE_TITLE_CNCX: (usize, usize) = (1, 0);

pub const INDX_TAG_NCX_FILEPOS: (usize, usize) = (1, 0);
pub const INDX_TAG_NCX_TEXT_CNCX: (usize, usize) = (3, 0);
pub const INDX_TAG_NCX_LEVEL: (usize, usize) = (4, 0);
pub const INDX_TAG_NCX_KIND_CNCX: (usize, usize) = (5, 0);
pub const INDX_TAG_NCX_POSFID: (usize, usize) = (6, 0);
pub const INDX_TAG_NCX_POSOFF: (usize, usize) = (6, 1);
pub const INDX_TAG_NCX_PARENT: (usize, usize) = (21, 0);
pub const INDX_TAG_NCX_CHILD_START: (usize, usize) = (22, 0);
pub const INDX_TAG_NCX_CHILD_END: (usize, usize) = (23, 0);

pub const INDX_TAG_SKEL_COUNT: (usize, usize) = (1, 0);
pub const INDX_TAG_SKEL_POSITION: (usize, usize) = (6, 0);
pub const INDX_TAG_SKEL_LENGTH: (usize, usize) = (6, 1);

pub const INDX_TAG_FRAG_AID_CNCX: (usize, usize) = (2, 0);
pub const INDX_TAG_FRAG_FILE_NR: (usize, usize) = (3, 0);
pub const INDX_TAG_FRAG_SEQUENCE_NR: (usize, usize) = (4, 0);
pub const INDX_TAG_FRAG_POSITION: (usize, usize) = (6, 0);
pub const INDX_TAG_FRAG_LENGTH: (usize, usize) = (6, 1);

pub const INDX_TAG_ORTH_POSITION: (usize, usize) = (1, 0);
pub const INDX_TAG_ORTH_LENGTH: (usize, usize) = (2, 0);

pub const INDX_TAGARR_ORTH_INFL: usize = 42;
pub const INDX_TAGARR_INFL_GROUPS: usize = 5;
pub const INDX_TAGARR_INFL_PARTS_V2: usize = 26;
pub const INDX_TAGARR_INFL_PARTS_V1: usize = 7;

pub const INDX_LABEL_SIZEMAX: usize = 1000;
pub const INDX_INFLTAG_SIZEMAX: usize = 25000;
pub const INDX_INFLBUF_SIZEMAX: usize = 500;
pub const INDX_INFLSTRINGS_MAX: usize = 500;
const ORDT_RECORD_MAXCNT: usize = 256;
const CNCX_RECORD_MAXCNT: usize = 0x0f;
const INDX_RECORD_MAXCNT: usize = 10000;
const INDX_TOTAL_MAXCNT: usize = INDX_RECORD_MAXCNT * 0xffff;
const INDX_NAME_SIZEMAX: usize = 0xff;
const INDX_TAGVALUES_MAX: usize = 100;

#[derive(Debug, Clone, Copy)]
struct TagxTag {
    tag: u8,
    values_count: u8,
    bitmask: u8,
    control_byte: u8,
}

#[derive(Debug, Default)]
struct Tagx {
    tags: Vec<TagxTag>,
    control_byte_count: usize,
}

#[derive(Debug, Default)]
struct Ordt {
    ordt1: Vec<u8>,
    ordt2: Vec<u16>,
    ordt_type: usize,
    offsets_count: usize,
}

fn indx_get_label(buf: &mut BufferRef<'_>, length: usize, has_ligatures: bool) -> Result<Vec<u8>> {
    if buf.remaining() < length {
        return Err(MobiError::BufferEnd);
    }
    let mut out = Vec::with_capacity(length.min(INDX_LABEL_SIZEMAX));
    let mut i = 0usize;
    while i < length && out.len() < INDX_LABEL_SIZEMAX {
        let mut c = buf.get8()?;
        i += 1;
        if c == 0 {
            c = b'?';
        }
        if c <= 5 && has_ligatures {
            if let Ok(c2) = buf.get8() {
                let lig = ligature_to_cp1252(c, c2);
                if lig == 0 {
                    buf.seek(-1)?;
                    c = b'?';
                } else {
                    c = lig;
                    i += 1;
                }
            } else {
                c = b'?';
            }
        }
        out.push(c);
    }
    Ok(out)
}

fn parse_ordt(data: &[u8], ordt: &mut Ordt, ordt1_pos: usize, ordt2_pos: usize) -> Result<()> {
    let mut buf = BufferRef::new(data);
    buf.set_pos(ordt1_pos)?;
    if buf.match_magic(ORDT_MAGIC) {
        buf.seek(4)?;
        if buf.remaining() < ordt.offsets_count {
            return Err(MobiError::corrupt("ORDT1 section too long"));
        }
        ordt.ordt1 = buf.get_slice(ordt.offsets_count)?.to_vec();
    }
    buf.set_pos(ordt2_pos)?;
    if buf.match_magic(ORDT_MAGIC) {
        buf.seek(4)?;
        if buf.remaining() < ordt.offsets_count * 2 {
            return Err(MobiError::corrupt("ORDT2 section too long"));
        }
        ordt.ordt2.reserve(ordt.offsets_count);
        for _ in 0..ordt.offsets_count {
            ordt.ordt2.push(buf.get16()?);
        }
    }
    Ok(())
}

fn parse_tagx(buf: &mut BufferRef<'_>) -> Result<Tagx> {
    buf.seek(4)?; // skip "TAGX"
    let tagx_len = buf.get32()? as usize;
    if tagx_len < 12 {
        return Err(MobiError::corrupt("TAGX record too short"));
    }
    let control_byte_count = buf.get32()? as usize;
    let body_len = tagx_len - 12;
    if buf.remaining() < body_len {
        return Err(MobiError::corrupt("TAGX record too long"));
    }
    let count = body_len / 4;
    let mut tags = Vec::with_capacity(count);
    let mut counted_cb = 0usize;
    for _ in 0..count {
        let tag = buf.get8()?;
        let values_count = buf.get8()?;
        let bitmask = buf.get8()?;
        let control_byte = buf.get8()?;
        if control_byte != 0 {
            counted_cb += 1;
        }
        tags.push(TagxTag {
            tag,
            values_count,
            bitmask,
            control_byte,
        });
    }
    if control_byte_count != counted_cb {
        return Err(MobiError::corrupt("TAGX control byte count mismatch"));
    }
    Ok(Tagx {
        tags,
        control_byte_count,
    })
}

fn parse_idxt(buf: &mut BufferRef<'_>, entries_count: usize) -> Result<Vec<usize>> {
    let idxt_offset = buf.offset;
    let magic = buf.get_slice(4)?;
    if magic != IDXT_MAGIC {
        return Err(MobiError::corrupt("IDXT wrong magic"));
    }
    let mut offsets = Vec::with_capacity(entries_count + 1);
    for _ in 0..entries_count {
        offsets.push(usize::from(buf.get16()?));
    }
    offsets.push(idxt_offset);
    Ok(offsets)
}

fn ordt_get_unit(ordt: &Ordt, buf: &mut BufferRef<'_>) -> Result<(u16, usize)> {
    if ordt.ordt_type == 1 {
        Ok((u16::from(buf.get8()?), 1))
    } else {
        Ok((buf.get16()?, 2))
    }
}

fn ordt_lookup(ordt: &Ordt, offset: u16) -> u16 {
    ordt.ordt2
        .get(usize::from(offset))
        .copied()
        .unwrap_or(offset)
}

fn getstring_ordt(ordt: &Ordt, buf: &mut BufferRef<'_>, length: usize) -> Result<Vec<u8>> {
    let mut i = 0usize;
    let mut out = Vec::with_capacity(length.min(INDX_LABEL_SIZEMAX));
    while i < length {
        let (off, n) = ordt_get_unit(ordt, buf)?;
        i += n;
        let mut codepoint = u32::from(ordt_lookup(ordt, off));
        if codepoint <= 5 && i < length {
            let (off2, k) = ordt_get_unit(ordt, buf)?;
            let cp2 = u32::from(ordt_lookup(ordt, off2));
            let lig = u32::from(ligature_to_utf16(codepoint, cp2));
            if lig == 0xfffd {
                buf.seek(-(k as isize))?;
            } else {
                i += k;
            }
            codepoint = lig;
        }
        if (0xd800..=0xdbff).contains(&codepoint) && i < length {
            let (off2, k) = ordt_get_unit(ordt, buf)?;
            let cp2 = u32::from(ordt_lookup(ordt, off2));
            if (0xdc00..=0xdfff).contains(&cp2) {
                i += k;
                codepoint = (codepoint << 10) + cp2 - 0x35f_dc00;
            } else {
                buf.seek(-(k as isize))?;
                codepoint = 0xfffd;
            }
        }
        if (0xdc00..=0xdfff).contains(&codepoint)
            || (0xfdd0..=0xfdef).contains(&codepoint)
            || (codepoint & 0xfffe) == 0xfffe
            || codepoint == 0
        {
            codepoint = 0xfffd;
        }
        let ch = char::from_u32(codepoint).unwrap_or('\u{fffd}');
        let mut tmp = [0u8; 4];
        let encoded = ch.encode_utf8(&mut tmp).as_bytes();
        if out.len() + encoded.len() >= INDX_LABEL_SIZEMAX {
            break;
        }
        out.extend_from_slice(encoded);
    }
    Ok(out)
}

fn parse_index_entry(
    data: &[u8],
    indx: &MobiIndx,
    offsets: &[usize],
    tagx: &Tagx,
    ordt: &Ordt,
    curr_number: usize,
) -> Result<IndexEntry> {
    let start = offsets[curr_number];
    let end = offsets[curr_number + 1];
    if end < start || end > data.len() {
        return Err(MobiError::corrupt("INDX entry offset out of bounds"));
    }
    let entry_length = end - start;
    if start + entry_length >= data.len() {
        return Err(MobiError::corrupt("INDX entry length out of bounds"));
    }
    let mut buf = BufferRef::new(&data[..end]);
    buf.offset = start;
    let label_length = usize::from(buf.get8()?);
    if label_length > entry_length {
        return Err(MobiError::corrupt("INDX label length too long"));
    }
    let label = if !ordt.ordt2.is_empty() {
        getstring_ordt(ordt, &mut buf, label_length)?
    } else {
        indx_get_label(&mut buf, label_length, indx.ligt_entries_count != 0)?
    };
    let cb_start = buf.offset;
    let cb_end = cb_start
        .checked_add(tagx.control_byte_count)
        .ok_or_else(|| MobiError::corrupt("Control bytes overflow"))?;
    if cb_end > buf.maxlen() {
        return Err(MobiError::corrupt("Control bytes beyond entry end"));
    }
    let control_bytes = &data[cb_start..cb_end];
    buf.offset = cb_end;

    let mut tags = Vec::new();
    if !tagx.tags.is_empty() {
        let mut ptagx = Vec::with_capacity(tagx.tags.len());
        let mut cb_idx = 0usize;
        for t in &tagx.tags {
            if t.control_byte == 1 {
                cb_idx += 1;
                continue;
            }
            if cb_idx >= control_bytes.len() {
                return Err(MobiError::corrupt("Control byte index out of bounds"));
            }
            let mut value = u32::from(control_bytes[cb_idx] & t.bitmask);
            if value != 0 {
                let mut value_count = MOBI_NOTSET;
                let mut value_bytes = MOBI_NOTSET;
                if value == u32::from(t.bitmask) {
                    if bitcount(t.bitmask) > 1 {
                        let (vb, _) = buf.get_varlen()?;
                        value_bytes = vb;
                    } else {
                        value_count = 1;
                    }
                } else {
                    let mut mask = t.bitmask;
                    while (mask & 1) == 0 {
                        mask >>= 1;
                        value >>= 1;
                    }
                    value_count = value;
                }
                ptagx.push((t.tag, t.values_count, value_count, value_bytes));
            }
        }
        for (tag, tag_value_count, value_count, value_bytes) in ptagx {
            let mut tagvalues = Vec::new();
            if value_count != MOBI_NOTSET {
                let count = (value_count as usize).saturating_mul(usize::from(tag_value_count));
                for _ in 0..count {
                    if tagvalues.len() >= INDX_TAGVALUES_MAX {
                        break;
                    }
                    let (v, _) = buf.get_varlen()?;
                    tagvalues.push(v);
                }
            } else {
                let mut read_bytes = 0usize;
                while read_bytes < value_bytes as usize && tagvalues.len() < INDX_TAGVALUES_MAX {
                    let (v, n) = buf.get_varlen()?;
                    read_bytes += n;
                    tagvalues.push(v);
                }
            }
            tags.push(IndexTag {
                tagid: usize::from(tag),
                tagvalues,
            });
        }
    }
    Ok(IndexEntry { label, tags })
}

fn parse_indx_record(
    data: &[u8],
    indx: &mut MobiIndx,
    tagx: &mut Tagx,
    ordt: &mut Ordt,
) -> Result<()> {
    if data.len() < 28 {
        return Err(MobiError::corrupt("INDX record too short"));
    }
    let mut buf = BufferRef::new(data);
    let magic = buf.get_slice(4)?;
    let header_length = buf.get32()? as usize;
    if magic != INDX_MAGIC || header_length == 0 || header_length > data.len() {
        return Err(MobiError::corrupt("INDX wrong magic or header length"));
    }
    buf.seek(4)?; // 8
    let indx_type = buf.get32()? as usize; // 12
    buf.seek(4)?; // 16
    let idxt_offset = buf.get32()? as usize; // 20
    let entries_count = buf.get32()? as usize; // 24
    if entries_count > INDX_RECORD_MAXCNT {
        return Err(MobiError::corrupt("Too many INDX entries in record"));
    }

    if buf.match_magic_offset(TAGX_MAGIC, header_length) && indx.total_entries_count == 0 {
        // Meta INDX record containing TAGX (and optional ORDT)
        let mut hbuf = BufferRef::new(&data[..header_length]);
        hbuf.offset = buf.offset;
        let enc_raw = hbuf.get32()?; // 28
        let encoding = if enc_raw == MOBI_NOTSET {
            Encoding::Cp1252
        } else {
            Encoding::from_u32(enc_raw)
        };
        hbuf.seek(4)?; // 32
        let total_entries_count = hbuf.get32()? as usize; // 36
        if total_entries_count > INDX_TOTAL_MAXCNT {
            return Err(MobiError::corrupt("Too many total INDX entries"));
        }
        let mut ordt_offset = hbuf.get32()? as usize; // 40
        if ordt_offset.saturating_add(ORDT_RECORD_MAXCNT + 4) > data.len() {
            ordt_offset = 0;
        }
        let mut ligt_offset = hbuf.get32()? as usize; // 44
        let mut ligt_entries_count = hbuf.get32()? as usize; // 48
        if ligt_offset
            .saturating_add(ligt_entries_count.saturating_mul(4))
            .saturating_add(4)
            > data.len()
        {
            ligt_offset = 0;
            ligt_entries_count = 0;
        }
        let cncx_records_count = hbuf.get32()? as usize; // 52
        if cncx_records_count > CNCX_RECORD_MAXCNT {
            return Err(MobiError::corrupt("Too many CNCX records"));
        }

        let mut ordt_type = 0usize;
        let mut ordt_entries_count = 0usize;
        let mut ordt1_offset = 0usize;
        let mut ordt2_offset = 0usize;
        let mut index_name_offset = 0usize;
        let mut index_name_length = 0usize;
        if header_length >= 180 {
            hbuf.set_pos(164)?;
            ordt_type = hbuf.get32()? as usize;
            ordt_entries_count = hbuf.get32()? as usize;
            ordt1_offset = hbuf.get32()? as usize;
            ordt2_offset = hbuf.get32()? as usize;
            let entry_size: usize = if ordt_type == 0 { 1 } else { 2 };
            if ordt1_offset.saturating_add(entry_size.saturating_mul(ordt_entries_count))
                > data.len()
                || ordt2_offset.saturating_add(2usize.saturating_mul(ordt_entries_count))
                    > data.len()
            {
                ordt1_offset = 0;
                ordt2_offset = 0;
                ordt_entries_count = 0;
            }
            if header_length >= 188 {
                index_name_offset = hbuf.get32()? as usize;
                index_name_length = hbuf.get32()? as usize;
            }
        }

        buf.set_pos(header_length)?;
        *tagx = parse_tagx(&mut buf)?;
        if ordt_entries_count > 0 {
            ordt.offsets_count = ordt_entries_count;
            ordt.ordt_type = ordt_type;
            parse_ordt(data, ordt, ordt1_offset, ordt2_offset)?;
        }
        if index_name_offset > 0
            && index_name_length > 0
            && index_name_offset < header_length
            && index_name_length <= header_length - index_name_offset
            && index_name_length < INDX_NAME_SIZEMAX
        {
            let name_bytes = &data[index_name_offset..index_name_offset + index_name_length];
            indx.orth_index_name = Some(String::from_utf8_lossy(name_bytes).into_owned());
        }
        indx.encoding = encoding;
        indx.index_type = indx_type;
        indx.entries_count = entries_count;
        indx.total_entries_count = total_entries_count;
        if ligt_entries_count != 0 && !buf.match_magic_offset(LIGT_MAGIC, ligt_offset) {
            ligt_offset = 0;
            ligt_entries_count = 0;
        }
        indx.ligt_offset = ligt_offset;
        indx.ligt_entries_count = ligt_entries_count;
        indx.ordt_offset = ordt_offset;
        indx.cncx_records_count = cncx_records_count;
    } else {
        if idxt_offset == 0 {
            return Err(MobiError::corrupt("Missing IDXT offset"));
        }
        if idxt_offset
            .saturating_add(entries_count.saturating_mul(2))
            .saturating_add(4)
            > data.len()
        {
            return Err(MobiError::corrupt("IDXT entries beyond record end"));
        }
        buf.set_pos(idxt_offset)?;
        let offsets = parse_idxt(&mut buf, entries_count)?;
        if entries_count > 0 {
            indx.entries.reserve(entries_count);
            for i in 0..entries_count {
                if indx.entries.len() >= indx.total_entries_count {
                    return Err(MobiError::corrupt("INDX entry number beyond total"));
                }
                let entry = parse_index_entry(data, indx, &offsets, tagx, ordt, i)?;
                indx.entries.push(entry);
            }
            indx.entries_count = indx.entries.len();
        }
    }
    Ok(())
}

/// Parse a complete set of INDX records starting at `indx_record_number`.
pub fn parse_index(m: &MobiData, indx_record_number: usize) -> Result<MobiIndx> {
    let mut indx = MobiIndx::default();
    let mut tagx = Tagx::default();
    let mut ordt = Ordt::default();

    let first_rec = m
        .get_record_by_seqnumber(indx_record_number)
        .ok_or_else(|| MobiError::corrupt("INDX record not found"))?;
    parse_indx_record(&first_rec.data, &mut indx, &mut tagx, &mut ordt)?;

    let count = indx.entries_count;
    indx.entries_count = 0;
    let mut curr_idx = indx_record_number;
    for _ in 0..count {
        curr_idx += 1;
        let rec = m
            .get_record_by_seqnumber(curr_idx)
            .ok_or_else(|| MobiError::corrupt("INDX sub-record not found"))?;
        parse_indx_record(&rec.data, &mut indx, &mut tagx, &mut ordt)?;
    }
    if indx.entries_count != indx.total_entries_count {
        return Err(MobiError::corrupt(format!(
            "INDX entries count mismatch: {} != {}",
            indx.entries_count, indx.total_entries_count
        )));
    }
    if indx.cncx_records_count > 0 {
        for k in 0..indx.cncx_records_count {
            if let Some(rec) = m.get_record_by_seqnumber(curr_idx + 1 + k) {
                indx.cncx_records.push(rec.data.clone());
            } else {
                break;
            }
        }
    }
    Ok(indx)
}

pub fn get_indxentry_tagvalue(entry: &IndexEntry, tag_spec: (usize, usize)) -> Option<u32> {
    entry
        .tags
        .iter()
        .find(|t| t.tagid == tag_spec.0)
        .and_then(|t| t.tagvalues.get(tag_spec.1).copied())
}

pub fn get_indxentry_tagarray(entry: &IndexEntry, tagid: usize) -> Option<&[u32]> {
    entry
        .tags
        .iter()
        .find(|t| t.tagid == tagid)
        .map(|t| t.tagvalues.as_slice())
}

pub fn get_orth_entry_offset(entry: &IndexEntry) -> u32 {
    get_indxentry_tagvalue(entry, INDX_TAG_ORTH_POSITION).unwrap_or(MOBI_NOTSET)
}

pub fn get_orth_entry_length(entry: &IndexEntry) -> u32 {
    get_indxentry_tagvalue(entry, INDX_TAG_ORTH_LENGTH).unwrap_or(MOBI_NOTSET)
}

pub fn indx_has_tag(indx: Option<&MobiIndx>, tagid: usize) -> bool {
    let Some(indx) = indx else { return false };
    indx.entries
        .iter()
        .any(|e| e.tags.iter().any(|t| t.tagid == tagid))
}

pub fn get_cncx_string(cncx_records: &[Vec<u8>], cncx_offset: u32) -> Result<Vec<u8>> {
    let rec = cncx_records
        .first()
        .ok_or_else(|| MobiError::corrupt("Missing CNCX record"))?;
    let mut buf = BufferRef::new(rec);
    buf.set_pos(cncx_offset as usize)?;
    let (str_len, _) = buf.get_varlen()?;
    Ok(buf.get_slice(str_len as usize)?.to_vec())
}

pub fn get_cncx_string_utf8(
    cncx_records: &[Vec<u8>],
    cncx_offset: u32,
    encoding: Encoding,
) -> Result<String> {
    let raw = get_cncx_string(cncx_records, cncx_offset)?;
    let bytes = if encoding == Encoding::Cp1252 {
        cp1252_to_utf8(&raw)
    } else {
        raw
    };
    let nul = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Ok(String::from_utf8_lossy(&bytes[..nul]).into_owned())
}

pub fn get_cncx_string_flat(
    cncx_records: &[Vec<u8>],
    cncx_offset: u32,
    length: usize,
) -> Result<Vec<u8>> {
    let rec = cncx_records
        .first()
        .ok_or_else(|| MobiError::corrupt("Missing CNCX record"))?;
    let mut buf = BufferRef::new(rec);
    buf.set_pos(cncx_offset as usize)?;
    Ok(buf.get_slice(length)?.to_vec())
}

/// Apply compiled inflection rule to `base` bytes, returning the inflected form.
pub fn decode_infl(base: &[u8], rule: &[u8]) -> Result<Vec<u8>> {
    let mut decoded = base.to_vec();
    let mut pos: isize = decoded.len() as isize;
    let mut mode: u8 = b'i';
    let mut dir: u8 = b'<';

    for &c in rule {
        if c == 0 {
            break;
        }
        if c <= 4 {
            mode = if c <= 2 { b'i' } else { b'd' };
            let olddir = dir;
            dir = if (c & 2) != 0 { b'<' } else { b'>' };
            if olddir != dir && olddir != 0 {
                pos = if (c & 2) != 0 {
                    decoded.len() as isize
                } else {
                    0
                };
            }
        } else if c > 10 && c < 20 {
            if dir == b'>' {
                pos = decoded.len() as isize;
            }
            pos -= isize::from(c - 10);
            dir = 0;
        } else if mode == b'i' {
            if pos < 0 || pos as usize > decoded.len() || decoded.len() >= INDX_INFLBUF_SIZEMAX {
                return Err(MobiError::corrupt("Out of buffer in decode_infl insert"));
            }
            decoded.insert(pos as usize, c);
            if dir == b'>' {
                pos += 1;
            }
        } else {
            if dir == b'<' {
                pos -= 1;
            }
            if pos < 0 || pos as usize >= decoded.len() {
                return Err(MobiError::corrupt("Out of buffer in decode_infl delete"));
            }
            if decoded[pos as usize] != c {
                return Err(MobiError::corrupt("Character mismatch in decode_infl"));
            }
            decoded.remove(pos as usize);
        }
    }
    Ok(decoded)
}

/// Insert inflection v1 rules from `indx.entries[i]` into `trie`.
pub fn trie_insert_infl(trie: &mut MobiTrie, indx: &MobiIndx, i: usize) -> Result<()> {
    if indx.cncx_records.is_empty() {
        return Err(MobiError::corrupt("Missing CNCX record for infl v1"));
    }
    let entry = indx
        .entries
        .get(i)
        .ok_or_else(|| MobiError::corrupt("INDX entry index out of bounds"))?;
    for t in &entry.tags {
        if t.tagid == INDX_TAGARR_INFL_PARTS_V1 {
            let mut k = 0;
            while k + 1 < t.tagvalues.len() {
                let len = t.tagvalues[k] as usize;
                let offset = t.tagvalues[k + 1];
                let base = get_cncx_string_flat(&indx.cncx_records, offset, len)?;
                trie.insert_reversed(&base, entry.label.clone());
                k += 2;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trie_insert_infl_oob_returns_err() {
        let mut trie = MobiTrie::new();
        let mut indx = MobiIndx::default();
        indx.cncx_records.push(vec![0u8; 4]);
        assert!(trie_insert_infl(&mut trie, &indx, 0).is_err());
    }
}
