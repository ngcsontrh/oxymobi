//! Full rawml reconstruction (flow, resources, parts, links, dictionary markup, tags)
//! ported from libmobi `parse_rawml.c`.

use crate::buffer::BufferRef;
use crate::error::{MobiError, Result};
use crate::index::{
    INDX_INFLBUF_SIZEMAX, INDX_INFLSTRINGS_MAX, INDX_INFLTAG_SIZEMAX, INDX_LABEL_SIZEMAX,
    INDX_TAG_FRAG_FILE_NR, INDX_TAG_FRAG_LENGTH, INDX_TAG_ORTH_LENGTH, INDX_TAG_ORTH_POSITION,
    INDX_TAG_SKEL_COUNT, INDX_TAG_SKEL_LENGTH, INDX_TAG_SKEL_POSITION, INDX_TAGARR_INFL_GROUPS,
    INDX_TAGARR_INFL_PARTS_V1, INDX_TAGARR_INFL_PARTS_V2, INDX_TAGARR_ORTH_INFL, decode_infl,
    get_cncx_string, get_indxentry_tagarray, get_indxentry_tagvalue, indx_has_tag, parse_index,
    trie_insert_infl,
};
use crate::opf::build_opf;
use crate::read::parse_fdst;
use crate::structure::MobiTrie;
use crate::types::*;
use crate::util::{
    base32_decode, cp1252_to_utf8, decode_audio_resource, decode_font_resource,
    decode_video_resource, determine_flowpart_type, determine_resource_type, get_filemeta_by_type,
};

pub const MOBI_ATTRNAME_MAXSIZE: usize = 100;
pub const MOBI_ATTRVALUE_MAXSIZE: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrType {
    Id,
    Name,
}

pub struct AttrValue {
    pub start: usize,
    pub end: usize,
    pub value: Vec<u8>,
    pub is_url: bool,
}

#[inline]
fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// Find first occurrence of attribute value containing `needle` in HTML/CSS bytes.
pub fn find_attrvalue(data: &[u8], file_type: FileType, needle: &str) -> Option<AttrValue> {
    let nb = needle.as_bytes();
    if data.is_empty() || nb.len() > MOBI_ATTRNAME_MAXSIZE || nb.len() > data.len() {
        return None;
    }
    let data_end = data.len() - 1;
    if nb.len() > data_end {
        return None;
    }
    let (tag_open, tag_close) = if file_type == FileType::Css {
        (b'{', b'}')
    } else {
        (b'<', b'>')
    };
    let mut last_border = tag_close;
    let mut pos = 0usize;
    while pos <= data_end {
        let b = data[pos];
        if b == tag_open || b == tag_close {
            last_border = b;
        }
        if pos + nb.len() <= data_end && &data[pos..pos + nb.len()] == nb {
            if last_border != tag_open {
                pos += nb.len();
                continue;
            }
            let mut back = pos;
            while back > 0
                && !is_c_space(data[back])
                && data[back] != tag_open
                && data[back] != b'='
                && data[back] != b'('
            {
                back -= 1;
            }
            let is_url = data[back] == b'(';
            let start = back + 1;
            let mut fwd = start;
            let mut value = Vec::new();
            while fwd <= data_end
                && !is_c_space(data[fwd])
                && data[fwd] != tag_close
                && data[fwd] != b')'
                && value.len() < MOBI_ATTRVALUE_MAXSIZE
            {
                value.push(data[fwd]);
                fwd += 1;
            }
            if fwd <= data_end && fwd > start && data[fwd - 1] == b'/' && data[fwd] == b'>' {
                fwd -= 1;
                value.pop();
            }
            return Some(AttrValue {
                start,
                end: fwd,
                value,
                is_url,
            });
        }
        pos += 1;
    }
    None
}

fn search_links_kf7(data: &[u8], start_pos: usize) -> Option<AttrValue> {
    if start_pos >= data.len() {
        return None;
    }
    let slice = &data[start_pos..];
    let n1 = b"filepos=";
    let n2 = b"recindex=";
    let nlen = n1.len().max(n2.len());
    if slice.len() <= nlen {
        return None;
    }
    let data_end = slice.len() - 1;
    let mut last_border = b'<';
    let mut pos = 0usize;
    while pos <= data_end {
        let b = slice[pos];
        if b == b'<' || b == b'>' {
            last_border = b;
        }
        if pos + nlen <= data_end
            && (&slice[pos..pos + n1.len()] == n1 || &slice[pos..pos + n2.len()] == n2)
        {
            if last_border != b'<' {
                pos += nlen;
                continue;
            }
            let mut back = pos;
            loop {
                if is_c_space(slice[back]) || slice[back] == b'<' {
                    back += 1;
                    break;
                }
                if back == 0 {
                    break;
                }
                back -= 1;
            }
            let start = back;
            let mut fwd = start;
            let mut value = Vec::new();
            while fwd <= data_end
                && !is_c_space(slice[fwd])
                && slice[fwd] != b'>'
                && value.len() < MOBI_ATTRVALUE_MAXSIZE
            {
                value.push(slice[fwd]);
                fwd += 1;
            }
            if fwd <= data_end && fwd > start && slice[fwd - 1] == b'/' && slice[fwd] == b'>' {
                fwd -= 1;
                value.pop();
            }
            return Some(AttrValue {
                start: start_pos + start,
                end: start_pos + fwd,
                value,
                is_url: false,
            });
        }
        pos += 1;
    }
    None
}

fn find_attrname(data: &[u8], start_pos: usize, attrname: &str) -> Option<(usize, usize)> {
    if start_pos >= data.len() {
        return None;
    }
    let slice = &data[start_pos..];
    let needle = format!("{attrname}=");
    let nb = needle.as_bytes();
    if slice.len() <= nb.len() {
        return None;
    }
    let data_end = slice.len() - 1;
    let mut last_border = b'>';
    let mut pos = 0usize;
    while pos <= data_end {
        let b = slice[pos];
        if b == b'<' || b == b'>' {
            last_border = b;
        }
        if pos + nb.len() + 2 <= data_end && &slice[pos..pos + nb.len()] == nb {
            if last_border != b'<' {
                pos += nb.len();
                continue;
            }
            if pos > 0 && !is_c_space(slice[pos - 1]) && slice[pos - 1] != b'<' {
                pos += nb.len();
                continue;
            }
            let attr_start = pos;
            let mut fwd = pos + nb.len();
            if slice[fwd] != b'"' {
                pos += 1;
                continue;
            }
            fwd += 1;
            while fwd <= data_end {
                if slice[fwd] == b'"' {
                    return Some((start_pos + attr_start, start_pos + fwd + 1));
                }
                fwd += 1;
            }
            return None;
        }
        pos += 1;
    }
    None
}

/// Get value and offset of the first attribute named `attribute`.
fn get_attribute_value(data: &[u8], attribute: &str, only_quoted: bool) -> Option<(usize, String)> {
    let attr = format!("{attribute}=");
    let ab = attr.as_bytes();
    if data.len() < ab.len() {
        return None;
    }
    let mut last_border = 0u8;
    let mut pos = 0usize;
    while pos < data.len() {
        let b = data[pos];
        if b == b'<' || b == b'>' {
            last_border = b;
        }
        let rem = data.len() - pos;
        if rem > ab.len() + 1 && &data[pos..pos + ab.len()] == ab {
            if last_border == b'>' {
                pos += ab.len();
                continue;
            }
            if pos > 0 && data[pos - 1] != b'<' && !is_c_space(data[pos - 1]) {
                pos += ab.len();
                continue;
            }
            let mut p = pos + ab.len();
            let sep = if data[p] != b'\'' && data[p] != b'"' {
                if only_quoted {
                    pos += 1;
                    continue;
                }
                b' '
            } else {
                let s = data[p];
                p += 1;
                s
            };
            let val_start = p;
            let mut val = Vec::new();
            while p < data.len()
                && data[p] != sep
                && data[p] != b'>'
                && val.len() < MOBI_ATTRVALUE_MAXSIZE
            {
                val.push(data[p]);
                p += 1;
            }
            if p < data.len() && p > val_start && data[p - 1] == b'/' && data[p] == b'>' {
                val.pop();
            }
            return Some((val_start, String::from_utf8_lossy(&val).into_owned()));
        }
        pos += 1;
    }
    None
}

fn get_offset_by_posoff(rawml: &MobiRawml, pos_fid: usize, pos_off: usize) -> Result<(u32, usize)> {
    let frag = rawml.frag.as_ref().ok_or(MobiError::InitFailed)?;
    let skel = rawml.skel.as_ref().ok_or(MobiError::InitFailed)?;
    let entry = frag
        .entries
        .get(pos_fid)
        .ok_or_else(|| MobiError::corrupt("pos_fid out of bounds"))?;
    let mut offset = entry.label_str().parse::<usize>().unwrap_or(0);
    let file_nr = get_indxentry_tagvalue(entry, INDX_TAG_FRAG_FILE_NR)
        .ok_or_else(|| MobiError::corrupt("Missing frag file number"))?;
    let skel_entry = skel
        .entries
        .get(file_nr as usize)
        .ok_or_else(|| MobiError::corrupt("skel part number out of bounds"))?;
    let skel_pos = get_indxentry_tagvalue(skel_entry, INDX_TAG_SKEL_POSITION)
        .ok_or_else(|| MobiError::corrupt("Missing skel position"))? as usize;
    offset = offset
        .checked_sub(skel_pos)
        .and_then(|o| o.checked_add(pos_off))
        .ok_or_else(|| MobiError::corrupt("posoff offset overflow"))?;
    Ok((file_nr, offset))
}

pub fn get_id_by_posoff(
    rawml: &MobiRawml,
    pos_fid: usize,
    pos_off: usize,
    pref_attr: &mut AttrType,
) -> Result<(u32, String)> {
    let (file_number, offset) = get_offset_by_posoff(rawml, pos_fid, pos_off)?;
    let html = rawml
        .get_part_by_uid(file_number as usize)
        .ok_or_else(|| MobiError::corrupt("Markup part not found"))?;
    if offset > html.data.len() {
        return Err(MobiError::ParamErr);
    }
    let slice = &html.data[offset..];
    let attr_name = |a: AttrType| match a {
        AttrType::Id => "id",
        AttrType::Name => "name",
    };
    if let Some((_, id)) = get_attribute_value(slice, attr_name(*pref_attr), true) {
        return Ok((file_number, id));
    }
    let alt = match *pref_attr {
        AttrType::Id => AttrType::Name,
        AttrType::Name => AttrType::Id,
    };
    if let Some((_, id)) = get_attribute_value(slice, attr_name(alt), true) {
        *pref_attr = alt;
        return Ok((file_number, id));
    }
    Ok((file_number, String::new()))
}

fn reconstruct_resources(m: &MobiData, rawml: &mut MobiRawml) -> Result<()> {
    let mut first_res = m.get_first_resource_record();
    if first_res == MOBI_NOTSET as usize {
        first_res = 0;
    }
    if first_res >= m.rec.len() {
        return Ok(());
    }
    let mut uid = 0usize;
    for rec in &m.rec[first_res..] {
        let ftype = determine_resource_type(&rec.data);
        if ftype == FileType::Unknown {
            uid += 1;
            continue;
        }
        if ftype == FileType::Break {
            break;
        }
        let decoded = match ftype {
            FileType::Font => decode_font_resource(&rec.data).ok(),
            FileType::Audio => decode_audio_resource(&rec.data)
                .ok()
                .map(|d| (d, FileType::Mp3)),
            FileType::Video => decode_video_resource(&rec.data)
                .ok()
                .map(|d| (d, FileType::Mpg)),
            other => Some((rec.data.clone(), other)),
        };
        let cur_uid = uid;
        uid += 1;
        if let Some((data, out_type)) = decoded {
            rawml.resources.push(MobiPart {
                uid: cur_uid,
                file_type: out_type,
                data,
            });
        }
    }
    Ok(())
}

fn process_replica(text: &[u8]) -> Result<Vec<u8>> {
    let mut buf = BufferRef::new(text);
    buf.set_pos(12)?;
    let pdf_offset = buf.get32()? as usize;
    let pdf_length = buf.get32()? as usize;
    if pdf_length > text.len() {
        return Err(MobiError::corrupt("PDF size from replica header too large"));
    }
    buf.set_pos(pdf_offset)?;
    Ok(buf.get_slice(pdf_length)?.to_vec())
}

fn reconstruct_flow(rawml: &mut MobiRawml, text: &[u8]) -> Result<()> {
    if let Some(fdst) = rawml.fdst.clone() {
        for i in 0..fdst.fdst_section_count {
            let start = fdst.fdst_section_starts[i] as usize;
            let end = fdst.fdst_section_ends[i] as usize;
            if end < start || end > text.len() {
                return Err(MobiError::corrupt("Wrong FDST section range"));
            }
            let section_data = text[start..end].to_vec();
            let ftype = if i == 0 {
                FileType::Html
            } else {
                determine_flowpart_type(rawml, i)
            };
            rawml.flow.push(MobiPart {
                uid: i,
                file_type: ftype,
                data: section_data,
            });
        }
    } else {
        let (data, ftype) = if text.len() >= 4 && text.starts_with(REPLICA_MAGIC) {
            (process_replica(text)?, FileType::Pdf)
        } else {
            (text.to_vec(), FileType::Html)
        };
        rawml.flow.push(MobiPart {
            uid: 0,
            file_type: ftype,
            data,
        });
    }
    Ok(())
}

fn reconstruct_parts(rawml: &mut MobiRawml) -> Result<()> {
    let flow0 = rawml.flow.first().ok_or(MobiError::InitFailed)?;
    let skel_empty = rawml
        .skel
        .as_ref()
        .map(|s| s.entries.is_empty())
        .unwrap_or(true);
    if skel_empty {
        rawml.markup.push(MobiPart {
            uid: 0,
            file_type: flow0.file_type,
            data: flow0.data.clone(),
        });
        return Ok(());
    }
    let skel = rawml.skel.as_ref().ok_or(MobiError::InitFailed)?;
    let frag = rawml
        .frag
        .as_ref()
        .ok_or_else(|| MobiError::corrupt("Missing frag index for SKEL"))?;

    let mut buf = BufferRef::new(&flow0.data);
    let mut frag_idx = 0usize;
    let mut curr_position = 0usize;
    let mut remaining_frags = frag.total_entries_count;
    let mut markup = Vec::with_capacity(skel.entries.len());

    for (i, skel_entry) in skel.entries.iter().enumerate() {
        let fragments_count = get_indxentry_tagvalue(skel_entry, INDX_TAG_SKEL_COUNT)
            .ok_or_else(|| MobiError::corrupt("Missing SKEL frag count"))?
            as usize;
        if fragments_count > remaining_frags {
            return Err(MobiError::corrupt("Wrong count of fragments"));
        }
        remaining_frags -= fragments_count;
        let skel_pos = get_indxentry_tagvalue(skel_entry, INDX_TAG_SKEL_POSITION)
            .ok_or_else(|| MobiError::corrupt("Missing SKEL position"))?
            as usize;
        let skel_len = get_indxentry_tagvalue(skel_entry, INDX_TAG_SKEL_LENGTH)
            .ok_or_else(|| MobiError::corrupt("Missing SKEL length"))?
            as usize;
        if skel_pos.saturating_add(skel_len) > flow0.data.len() {
            return Err(MobiError::corrupt("SKEL slice out of bounds"));
        }
        buf.set_pos(skel_pos)?;
        let skel_bytes = buf.get_slice(skel_len)?;

        // Exact fragment list matching libmobi's mobi_list_insert (which shifts subsequent raw_offsets)
        let mut frags: Vec<(Option<usize>, &[u8])> = vec![(Some(0), skel_bytes)];
        let mut total_len = skel_len;
        let mut cursor = 0usize;

        for _ in 0..fragments_count {
            let fentry = frag
                .entries
                .get(frag_idx)
                .ok_or_else(|| MobiError::corrupt("Fragment index out of bounds"))?;
            let mut insert_pos = fentry.label_str().parse::<usize>().unwrap_or(0);
            if insert_pos < curr_position {
                return Err(MobiError::corrupt("Insert position before part start"));
            }
            let file_nr = get_indxentry_tagvalue(fentry, INDX_TAG_FRAG_FILE_NR)
                .ok_or_else(|| MobiError::corrupt("Missing frag file number"))?
                as usize;
            if file_nr != i {
                return Err(MobiError::corrupt("SKEL/FRAG part number mismatch"));
            }
            let frag_len = get_indxentry_tagvalue(fentry, INDX_TAG_FRAG_LENGTH)
                .ok_or_else(|| MobiError::corrupt("Missing frag length"))?
                as usize;
            insert_pos -= curr_position;
            if total_len < insert_pos {
                insert_pos = total_len;
            }
            let frag_bytes = buf.get_slice(frag_len)?;

            // Find matching raw fragment starting at cursor
            let found = frags
                .iter()
                .enumerate()
                .skip(cursor)
                .find_map(|(k, &(opt_off, data))| {
                    let raw_off = opt_off?;
                    (raw_off <= insert_pos && raw_off + data.len() >= insert_pos)
                        .then_some((k, raw_off))
                });
            if let Some((k, raw_off)) = found {
                let fdata = frags[k].1;

                let insert_at = if raw_off == insert_pos {
                    frags.insert(k, (Some(insert_pos), frag_bytes));
                    k
                } else if raw_off + fdata.len() == insert_pos {
                    frags.insert(k + 1, (Some(insert_pos), frag_bytes));
                    k + 1
                } else {
                    let rel = insert_pos - raw_off;
                    frags[k] = (Some(raw_off), &fdata[..rel]);
                    frags.insert(k + 1, (Some(insert_pos), frag_bytes));
                    frags.insert(k + 2, (Some(insert_pos), &fdata[rel..]));
                    k + 1
                };
                for item in &mut frags[insert_at + 1..] {
                    if let Some(ro) = item.0.as_mut() {
                        *ro += frag_len;
                    }
                }
                cursor = insert_at;
                total_len += frag_len;
            }
            frag_idx += 1;
        }

        let mut part_data = Vec::with_capacity(total_len);
        for (_, chunk) in frags {
            part_data.extend_from_slice(chunk);
        }
        curr_position += total_len;
        markup.push(MobiPart {
            uid: i,
            file_type: FileType::Html,
            data: part_data,
        });
    }
    rawml.markup = markup;
    Ok(())
}

fn posfid_to_link(
    rawml: &MobiRawml,
    value: &str,
    pref_attr: &mut AttrType,
) -> Result<Option<String>> {
    const PREFIX: &str = "kindle:pos:fid:";
    if value.len() < "kindle:pos:fid:0000:off:0000000000".len() {
        return Ok(None);
    }
    let Some(rest) = value.strip_prefix(PREFIX) else {
        return Ok(None);
    };
    if rest.as_bytes().get(4) != Some(&b':') {
        return Ok(None);
    }
    let Some(str_fid) = rest.get(..4) else {
        return Ok(None);
    };
    let Some(str_off) = rest.get(9..19) else {
        return Ok(None);
    };
    let mut pos_off = 0u32;
    let mut pos_fid = 0u32;
    base32_decode(&mut pos_off, str_off)?;
    base32_decode(&mut pos_fid, str_fid)?;
    let (part_id, id) = get_id_by_posoff(rawml, pos_fid as usize, pos_off as usize, pref_attr)?;
    if pos_off != 0 {
        let link = format!("\"part{part_id:05}.html#{id}\"");
        if link.len() > MOBI_ATTRVALUE_MAXSIZE + 1 {
            Ok(None)
        } else {
            Ok(Some(link))
        }
    } else {
        Ok(Some(format!("\"part{part_id:05}.html\"")))
    }
}

fn flow_to_link(rawml: &MobiRawml, value: &str) -> Option<String> {
    const PREFIX: &str = "kindle:flow:";
    if value.len() < "kindle:flow:0000?mime=".len() {
        return None;
    }
    let rest = value.strip_prefix(PREFIX)?;
    if rest.as_bytes().get(4) != Some(&b'?') {
        return None;
    }
    let str_fid = rest.get(..4)?;
    let flow = rawml.get_flow_by_fid(str_fid)?;
    let meta = get_filemeta_by_type(flow.file_type);
    Some(format!("\"flow{:05}.{}\"", flow.uid, meta.extension))
}

fn embed_to_link(rawml: &MobiRawml, value: &str) -> Option<String> {
    let v = value.trim_start_matches(|c: char| c == '"' || c == '\'' || c.is_ascii_whitespace());
    let rest = v.strip_prefix("kindle:embed:")?;
    let str_fid = rest.get(..4)?;
    let mut part_id = 0u32;
    if base32_decode(&mut part_id, str_fid).is_err() || part_id == 0 {
        return None;
    }
    part_id -= 1;
    let res = rawml.get_resource_by_uid(part_id as usize)?;
    let meta = get_filemeta_by_type(res.file_type);
    Some(format!("\"resource{part_id:05}.{}\"", meta.extension))
}

fn rewrite_links_kf8_in_part(
    part_data: &[u8],
    part_type: FileType,
    rawml: &MobiRawml,
) -> Result<Option<Vec<u8>>> {
    if part_data.is_empty() {
        return Ok(None);
    }
    let mut pos = 0usize;
    let mut data_in = 0usize;
    let mut out: Option<Vec<u8>> = None;
    let mut pref_attr = AttrType::Id;
    while pos < part_data.len() {
        let Some(found) = find_attrvalue(&part_data[pos..], part_type, "kindle:") else {
            break;
        };
        let abs_start = pos + found.start;
        let abs_end = pos + found.end;
        let val_str = String::from_utf8_lossy(&found.value);
        let replacement = if let Some(idx) = val_str.find("kindle:pos:fid:") {
            posfid_to_link(rawml, &val_str[idx..], &mut pref_attr)?
        } else if let Some(idx) = val_str.find("kindle:flow:") {
            flow_to_link(rawml, &val_str[idx..])
        } else if let Some(idx) = val_str.find("kindle:embed:") {
            embed_to_link(rawml, &val_str[idx..])
        } else {
            None
        };
        if let Some(link) = replacement {
            let buf = out.get_or_insert_with(|| Vec::with_capacity(part_data.len()));
            buf.extend_from_slice(&part_data[data_in..abs_start]);
            let trimmed = if found.is_url && link.len() >= 2 {
                &link[1..link.len() - 1]
            } else {
                &link
            };
            buf.extend_from_slice(trimmed.as_bytes());
            data_in = abs_end;
            pos = abs_end;
        } else {
            pos = abs_start;
            // Avoid infinite loop on unresolvable kindle: link
            if pos <= abs_end {
                pos = abs_end.max(abs_start + 1);
            }
        }
    }
    if let Some(ref mut buf) = out {
        buf.extend_from_slice(&part_data[data_in..]);
    }
    Ok(out)
}

fn reconstruct_links_kf8(rawml: &mut MobiRawml) -> Result<()> {
    // Snapshot rawml for immutable lookup during link rewriting (exact libmobi semantics:
    // links are rewritten against original markup/flow before committing updates)
    let mut markup_updates: Vec<(usize, Vec<u8>)> = Vec::new();
    for (idx, part) in rawml.markup.iter().enumerate() {
        if let Some(new_data) = rewrite_links_kf8_in_part(&part.data, part.file_type, rawml)? {
            markup_updates.push((idx, new_data));
        }
    }
    let mut flow_updates: Vec<(usize, Vec<u8>)> = Vec::new();
    for (idx, part) in rawml.flow.iter().enumerate().skip(1) {
        if let Some(new_data) = rewrite_links_kf8_in_part(&part.data, part.file_type, rawml)? {
            flow_updates.push((idx, new_data));
        }
    }
    for (idx, data) in markup_updates {
        rawml.markup[idx].data = data;
    }
    for (idx, data) in flow_updates {
        rawml.flow[idx].data = data;
    }
    Ok(())
}

fn get_filepos_array(data: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        let Some((rel, val)) = get_attribute_value(&data[pos..], "filepos", false) else {
            break;
        };
        pos += rel;
        let parsed = parse_leading_u64(&val);
        if parsed > 0 && parsed <= u64::from(u32::MAX) {
            out.push(parsed as u32);
        }
    }
    out
}

fn get_ncx_filepos_array(rawml: &MobiRawml) -> Vec<u32> {
    let mut out = Vec::new();
    for res in &rawml.resources {
        if res.file_type == FileType::Ncx {
            let mut pos = 0usize;
            while pos < res.data.len() {
                let Some((rel, val)) = get_attribute_value(&res.data[pos..], "src", false) else {
                    break;
                };
                pos += rel;
                if let Some(tail) = val.get(15..)
                    && !tail.is_empty()
                {
                    let parsed = parse_leading_u64(tail);
                    out.push(parsed as u32);
                } else {
                    out.push(0);
                }
            }
        }
    }
    out
}

fn parse_leading_u64(s: &str) -> u64 {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().unwrap_or(0)
}

fn reconstruct_infl_v2(infl: &MobiIndx, orth_entry: &IndexEntry) -> Result<Vec<u8>> {
    let Some(infl_groups) = get_indxentry_tagarray(orth_entry, INDX_TAGARR_ORTH_INFL) else {
        return Ok(Vec::new());
    };
    if infl_groups.is_empty() {
        return Ok(Vec::new());
    }
    let label = &orth_entry.label;
    if label.len() > INDX_INFLBUF_SIZEMAX {
        return Err(MobiError::corrupt("Infl entry label too long"));
    }
    if infl.cncx_records.is_empty() {
        return Err(MobiError::corrupt("Missing CNCX record for infl v2"));
    }
    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(b"<idx:infl>");
    let init_len = out.len() + "</idx:infl>".len();
    let mut outlen = init_len;

    for &offset in infl_groups {
        let entry = infl
            .entries
            .get(offset as usize)
            .ok_or_else(|| MobiError::corrupt("Invalid infl entry offset"))?;
        let groups = get_indxentry_tagarray(entry, INDX_TAGARR_INFL_GROUPS).unwrap_or(&[]);
        let parts = get_indxentry_tagarray(entry, INDX_TAGARR_INFL_PARTS_V2).unwrap_or(&[]);
        if groups.len() != parts.len() {
            return Err(MobiError::corrupt("infl groups/parts count mismatch"));
        }
        for j in 0..parts.len() {
            let group_name = get_cncx_string(&infl.cncx_records, groups[j])?;
            let part_entry = infl
                .entries
                .get(parts[j] as usize)
                .ok_or_else(|| MobiError::corrupt("Invalid infl part offset"))?;
            let decoded = decode_infl(label, &part_entry.label)?;
            if decoded.is_empty() {
                continue;
            }
            let mut tag = Vec::with_capacity(32 + group_name.len() + decoded.len());
            tag.extend_from_slice(b"<idx:iform");
            if !group_name.is_empty() {
                tag.extend_from_slice(b" name=\"");
                tag.extend_from_slice(&group_name);
                tag.push(b'"');
            }
            tag.extend_from_slice(b" value=\"");
            tag.extend_from_slice(&decoded);
            tag.extend_from_slice(b"\"/>");
            if tag.len() > INDX_INFLBUF_SIZEMAX {
                continue;
            }
            outlen += tag.len();
            if outlen > INDX_INFLTAG_SIZEMAX {
                return Err(MobiError::msg("Inflections text too long"));
            }
            out.extend_from_slice(&tag);
        }
    }
    if outlen == init_len {
        Ok(Vec::new())
    } else {
        out.extend_from_slice(b"</idx:infl>");
        Ok(out)
    }
}

fn reconstruct_infl_v1(trie: &MobiTrie, orth_entry: &IndexEntry) -> Result<Vec<u8>> {
    let label = &orth_entry.label;
    if label.len() > INDX_INFLBUF_SIZEMAX {
        return Err(MobiError::corrupt("Infl v1 entry label too long"));
    }
    let infl_strings = trie.get_inflgroups(label, INDX_INFLSTRINGS_MAX, INDX_LABEL_SIZEMAX);
    if infl_strings.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(b"<idx:infl>");
    let init_len = out.len() + "</idx:infl>".len();
    let mut outlen = init_len;
    for decoded in infl_strings {
        if decoded.is_empty() {
            continue;
        }
        let mut tag = Vec::with_capacity(24 + decoded.len());
        tag.extend_from_slice(b"<idx:iform value=\"");
        tag.extend_from_slice(&decoded);
        tag.extend_from_slice(b"\"/>");
        if tag.len() > INDX_INFLBUF_SIZEMAX {
            continue;
        }
        outlen += tag.len();
        if outlen > INDX_INFLTAG_SIZEMAX {
            break;
        }
        out.extend_from_slice(&tag);
    }
    if outlen == init_len {
        Ok(Vec::new())
    } else {
        out.extend_from_slice(b"</idx:infl>");
        Ok(out)
    }
}

fn collect_orth_insertions(
    rawml: &MobiRawml,
    raw_len: usize,
    inserts: &mut Vec<(usize, usize, Vec<u8>)>,
    seq: &mut usize,
) -> Result<()> {
    let Some(orth) = rawml.orth.as_ref() else {
        return Ok(());
    };
    let is_infl_v2 = indx_has_tag(Some(orth), INDX_TAGARR_ORTH_INFL);
    let mut is_infl_v1 =
        !is_infl_v2 && indx_has_tag(rawml.infl.as_ref(), INDX_TAGARR_INFL_PARTS_V1);
    let mut trie = MobiTrie::new();
    if is_infl_v1 && let Some(infl) = rawml.infl.as_ref() {
        for j in 0..infl.entries.len() {
            if trie_insert_infl(&mut trie, infl, j).is_err() {
                is_infl_v1 = false;
                break;
            }
        }
    }

    for orth_entry in &orth.entries {
        let Some(entry_startpos) = get_indxentry_tagvalue(orth_entry, INDX_TAG_ORTH_POSITION)
        else {
            continue;
        };
        let entry_textlen = get_indxentry_tagvalue(orth_entry, INDX_TAG_ORTH_LENGTH).unwrap_or(0);
        let infl_tag = if let Some(infl) = rawml.infl.as_ref() {
            if is_infl_v2 {
                reconstruct_infl_v2(infl, orth_entry)?
            } else if is_infl_v1 {
                reconstruct_infl_v1(&trie, orth_entry)?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let label = &orth_entry.label;
        let mut entry_bytes = Vec::with_capacity(72 + label.len() + infl_tag.len());
        if entry_textlen == 0 {
            entry_bytes.extend_from_slice(b"<idx:entry><idx:orth value=\"");
            entry_bytes.extend_from_slice(label);
            entry_bytes.extend_from_slice(b"\">");
            entry_bytes.extend_from_slice(&infl_tag);
            entry_bytes.extend_from_slice(b"</idx:orth></idx:entry>");
        } else {
            entry_bytes.extend_from_slice(b"<idx:entry scriptable=\"yes\"><idx:orth value=\"");
            entry_bytes.extend_from_slice(label);
            entry_bytes.extend_from_slice(b"\">");
            entry_bytes.extend_from_slice(&infl_tag);
            entry_bytes.extend_from_slice(b"</idx:orth>");
        }

        let start = entry_startpos as usize;
        if start <= raw_len {
            inserts.push((start, *seq, entry_bytes));
            *seq += 1;
            if entry_textlen > 0 {
                let end = start.saturating_add(entry_textlen as usize);
                if end <= raw_len {
                    inserts.push((end, *seq, b"</idx:entry>".to_vec()));
                    *seq += 1;
                }
            }
        }
    }
    Ok(())
}

/// Segment of the KF7 document after attribute rewriting.
enum Seg {
    Raw { start: usize, end: usize },
    Replaced(Vec<u8>),
}

fn reconstruct_links_kf7(rawml: &mut MobiRawml) -> Result<()> {
    let raw_data = rawml.markup[0].data.clone();
    let raw_len = raw_data.len();

    let mut links = get_filepos_array(&raw_data);
    links.extend(get_ncx_filepos_array(rawml));
    links.sort_unstable();
    links.dedup();

    // Rewrite filepos= and (hi|lo)?recindex= while preserving raw offset ranges
    let mut segs: Vec<Seg> = Vec::new();
    let mut data_in = 0usize;
    let mut pos = 0usize;
    while pos < raw_len {
        let Some(found) = search_links_kf7(&raw_data, pos) else {
            break;
        };
        let mut data_cur = found.start;
        pos = found.end;
        let attr_str = String::from_utf8_lossy(&found.value);
        let Some(digit_idx) = attr_str.find(|c: char| c.is_ascii_digit()) else {
            continue;
        };
        let first_byte = found.value.first().copied().unwrap_or(0);
        let link = match first_byte {
            b'f' => {
                let target = parse_leading_u64(&attr_str[digit_idx..]) as u32;
                format!("href=\"#{target:010}\"")
            }
            b'h' | b'l' | b'r' => {
                if first_byte == b'h' || first_byte == b'l' {
                    data_cur += 2;
                }
                let mut target = parse_leading_u64(&attr_str[digit_idx..]) as usize;
                target = target.saturating_sub(1);
                let ft = rawml.get_resourcetype_by_uid(target);
                let fm = get_filemeta_by_type(ft);
                format!("src=\"resource{target:05}.{}\"", fm.extension)
            }
            _ => continue,
        };
        if data_cur < data_in {
            return Err(MobiError::corrupt("KF7 link offset rewind"));
        }
        segs.push(Seg::Raw {
            start: data_in,
            end: data_cur,
        });
        segs.push(Seg::Replaced(link.into_bytes()));
        data_in = found.end;
    }
    if segs.is_empty() {
        segs.push(Seg::Raw {
            start: 0,
            end: raw_len,
        });
    } else {
        segs.push(Seg::Raw {
            start: data_in,
            end: raw_len,
        });
    }

    // Split Raw segments at link anchor offsets first, matching mobi_list_insert.
    // This produces the exact segment layout that mobi_reconstruct_orth scans.
    let mut nodes: Vec<Seg> = Vec::with_capacity(segs.len() + links.len() * 2);
    let mut li = 0usize;
    for seg in segs {
        match seg {
            Seg::Replaced(bytes) => nodes.push(Seg::Replaced(bytes)),
            Seg::Raw { start, end } => {
                let mut cur = start;
                while li < links.len() && (links[li] as usize) < start {
                    li += 1;
                }
                while li < links.len() && (links[li] as usize) <= end {
                    let off = links[li] as usize;
                    let anchor = format!("<a id=\"{off:010}\"></a>").into_bytes();
                    if off == cur {
                        nodes.push(Seg::Replaced(anchor));
                    } else if off == end {
                        nodes.push(Seg::Raw { start: cur, end });
                        nodes.push(Seg::Replaced(anchor));
                        cur = end;
                    } else {
                        nodes.push(Seg::Raw {
                            start: cur,
                            end: off,
                        });
                        nodes.push(Seg::Replaced(anchor));
                        cur = off;
                    }
                    li += 1;
                }
                if cur < end || (start == end && nodes.is_empty()) {
                    nodes.push(Seg::Raw { start: cur, end });
                }
            }
        }
    }

    // Collect dictionary orth insertions in exact orth index order
    let mut orth_inserts: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    let mut seq = 0usize;
    collect_orth_insertions(rawml, raw_len, &mut orth_inserts, &mut seq)?;

    if orth_inserts.is_empty() {
        let mut out = Vec::with_capacity(raw_len + links.len() * 24);
        for node in nodes {
            match node {
                Seg::Raw { start, end } => out.extend_from_slice(&raw_data[start..end]),
                Seg::Replaced(bytes) => out.extend_from_slice(&bytes),
            }
        }
        rawml.markup[0].data = out;
        return Ok(());
    }

    // Attach orth insertions to the exact raw segment that libmobi's mobi_list_insert hits.
    // Track index of each Raw segment in `nodes` for fast cursor scanning.
    let raw_indices: Vec<(usize, usize, usize)> = nodes
        .iter()
        .enumerate()
        .filter_map(|(ni, n)| match *n {
            Seg::Raw { start, end } => Some((ni, start, end)),
            Seg::Replaced(_) => None,
        })
        .collect();
    let nr = raw_indices.len();
    let mut before: Vec<Vec<Vec<u8>>> = vec![Vec::new(); nr];
    let mut mid: Vec<Vec<(usize, usize, Vec<u8>)>> = vec![Vec::new(); nr];
    let mut after: Vec<Vec<Vec<u8>>> = vec![Vec::new(); nr];

    // cursor_pos: index into raw_indices, and `skip_curr` if previous insert was placed
    // *after* raw_indices[cursor_pos] (or *before* it, matching mobi_list_insert setting *curr = new).
    let mut cursor = 0usize;
    let mut after_curr = false;
    let mut prev_off = 0usize;

    for (off, s, bytes) in orth_inserts {
        if off < prev_off {
            cursor = 0;
            after_curr = false;
        }
        let search_start = if after_curr { cursor + 1 } else { cursor };
        // Binary search would miss non-monotonic raw segments, though raw segments are monotonic here.
        let found = raw_indices
            .iter()
            .enumerate()
            .take(nr)
            .skip(search_start)
            .find_map(|(k, &(_, st, en))| (st <= off && off <= en).then_some(k));
        if let Some(k) = found {
            let (_, st, en) = raw_indices[k];
            if off == st {
                before[k].push(bytes);
                cursor = k;
                after_curr = false;
            } else if off == en {
                after[k].push(bytes);
                cursor = k;
                after_curr = true;
            } else {
                mid[k].push((off, s, bytes));
                cursor = k;
                after_curr = false;
            }
        }
        prev_off = off;
    }

    // Build reverse lookup: node index -> raw_indices position
    let mut node_to_raw = vec![usize::MAX; nodes.len()];
    for (k, &(ni, _, _)) in raw_indices.iter().enumerate() {
        node_to_raw[ni] = k;
    }

    let mut out = Vec::with_capacity(raw_len + raw_len / 4);
    for (ni, node) in nodes.into_iter().enumerate() {
        match node {
            Seg::Replaced(bytes) => out.extend_from_slice(&bytes),
            Seg::Raw { start, end } => {
                let k = node_to_raw[ni];
                for b in &before[k] {
                    out.extend_from_slice(b);
                }
                if mid[k].is_empty() {
                    out.extend_from_slice(&raw_data[start..end]);
                } else {
                    mid[k].sort_unstable_by_key(|&(off, s, _)| (off, s));
                    let mut cur = start;
                    for (off, _, bytes) in &mid[k] {
                        if *off > cur {
                            out.extend_from_slice(&raw_data[cur..*off]);
                            cur = *off;
                        }
                        out.extend_from_slice(bytes);
                    }
                    if cur < end {
                        out.extend_from_slice(&raw_data[cur..end]);
                    }
                }
                for b in &after[k] {
                    out.extend_from_slice(b);
                }
            }
        }
    }
    rawml.markup[0].data = out;
    Ok(())
}

fn strip_mobitags_from_bytes(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return None;
    }
    let mut pos = 0usize;
    let mut data_in = 0usize;
    let mut out: Option<Vec<u8>> = None;
    while let Some((start, end)) = find_attrname(data, pos, "aid") {
        let buf = out.get_or_insert_with(|| Vec::with_capacity(data.len()));
        buf.extend_from_slice(&data[data_in..start]);
        data_in = end;
        pos = end;
    }
    if let Some(ref mut buf) = out {
        buf.extend_from_slice(&data[data_in..]);
    }
    out
}

fn iterate_txtparts<F>(rawml: &mut MobiRawml, mut f: F)
where
    F: FnMut(&mut MobiPart),
{
    for part in &mut rawml.markup {
        if matches!(part.file_type, FileType::Html | FileType::Css) {
            f(part);
        }
    }
    for part in rawml.flow.iter_mut().skip(1) {
        if matches!(part.file_type, FileType::Html | FileType::Css) {
            f(part);
        }
    }
}

/// Parse raw MOBI records into `MobiRawml` with full reconstruction enabled.
pub fn parse_rawml(m: &MobiData) -> Result<MobiRawml> {
    parse_rawml_opt(m, true, true, true)
}

/// Parse raw MOBI records into `MobiRawml`, matching `mobi_parse_rawml_opt`.
pub fn parse_rawml_opt(
    m: &MobiData,
    parse_toc: bool,
    parse_dict: bool,
    reconstruct: bool,
) -> Result<MobiRawml> {
    let mut rawml = MobiRawml::new(m);
    let _maxlen = m
        .get_text_maxsize()
        .ok_or_else(|| MobiError::corrupt("Insane text length"))?;
    let text = m.get_rawml()?;

    if m.exists_fdst()
        && m.mh
            .as_ref()
            .and_then(|mh| mh.fdst_section_count)
            .unwrap_or(0)
            > 1
    {
        rawml.fdst = Some(parse_fdst(m)?);
    }

    reconstruct_flow(&mut rawml, &text)?;
    reconstruct_resources(m, &mut rawml)?;

    let offset = m.get_kf8offset();
    if m.exists_skel_indx()
        && m.exists_frag_indx()
        && let Some(idx) = m.mh.as_ref().and_then(|mh| mh.skeleton_index)
    {
        rawml.skel = Some(parse_index(m, idx as usize + offset)?);
    }
    if m.exists_frag_indx()
        && let Some(idx) = m.mh.as_ref().and_then(|mh| mh.fragment_index)
    {
        rawml.frag = Some(parse_index(m, idx as usize + offset)?);
    }
    if parse_toc {
        if m.exists_guide_indx()
            && let Some(idx) = m.mh.as_ref().and_then(|mh| mh.guide_index)
        {
            rawml.guide = Some(parse_index(m, idx as usize + offset)?);
        }
        if m.exists_ncx()
            && let Some(idx) = m.mh.as_ref().and_then(|mh| mh.ncx_index)
        {
            rawml.ncx = Some(parse_index(m, idx as usize + offset)?);
        }
    }
    if parse_dict
        && m.is_dictionary()
        && let Some(orth_idx) = m.mh.as_ref().and_then(|mh| mh.orth_index)
    {
        rawml.orth = Some(parse_index(m, orth_idx as usize + offset)?);
        if m.exists_infl()
            && let Some(infl_idx) = m.mh.as_ref().and_then(|mh| mh.infl_index)
        {
            rawml.infl = Some(parse_index(m, infl_idx as usize + offset)?);
        }
    }

    reconstruct_parts(&mut rawml)?;

    if reconstruct {
        build_opf(&mut rawml, m)?;
        if rawml.is_kf8() {
            reconstruct_links_kf8(&mut rawml)?;
        } else {
            reconstruct_links_kf7(&mut rawml)?;
        }
        if m.is_kf8() {
            iterate_txtparts(&mut rawml, |part| {
                if part.file_type == FileType::Html
                    && let Some(stripped) = strip_mobitags_from_bytes(&part.data)
                {
                    part.data = stripped;
                }
            });
        }
    }

    if m.is_cp1252() {
        iterate_txtparts(&mut rawml, |part| {
            part.data = cp1252_to_utf8(&part.data);
        });
    }

    Ok(rawml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kf8_link_parsers_multibyte_utf8_no_panic() {
        let m = MobiData::new();
        let rawml = MobiRawml::new(&m);
        let mut pref = AttrType::Id;

        // Multi-byte UTF-8 straddling byte indices 9 and 19
        let bad_posfid = "kindle:pos:fid:0000:off:\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}";
        assert!(posfid_to_link(&rawml, bad_posfid, &mut pref).is_ok());
        let bad_posfid2 = "kindle:pos:fid:0000:漢漢漢漢漢漢";
        assert!(posfid_to_link(&rawml, bad_posfid2, &mut pref).is_ok());

        // Multi-byte UTF-8 straddling byte index 4 after kindle:embed:
        let bad_embed = "kindle:embed:\u{FFFD}\u{FFFD}";
        assert!(embed_to_link(&rawml, bad_embed).is_none());

        // Multi-byte UTF-8 in flow link
        let bad_flow = "kindle:flow:漢?mime=text/css";
        assert!(flow_to_link(&rawml, bad_flow).is_none());
    }

    #[test]
    fn test_get_ncx_filepos_array_multibyte_no_panic() {
        let m = MobiData::new();
        let mut rawml = MobiRawml::new(&m);
        // 14 ASCII bytes + 3-byte UTF-8 char straddling byte index 15
        let ncx = b"<content src=\"aaaaaaaaaaaaaa\xe6\xbc\xa2123\"/>".to_vec();
        rawml.resources.push(MobiPart {
            uid: 0,
            file_type: FileType::Ncx,
            data: ncx,
        });
        assert_eq!(get_ncx_filepos_array(&rawml), vec![0]);
    }
}
