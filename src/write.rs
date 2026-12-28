//! MOBI document writing functions ported from libmobi `write.c`.

use std::fs::File;
use std::io::Write;
use std::path::Path;

use crate::buffer::MobiBuffer;
use crate::error::{MobiError, Result};
use crate::types::*;

const MOBI_HEADER_MAXLEN: usize = 280;
const MOBI_RECORD0_PADDING: usize = 0x2002;

/// Write a `MobiData` document to a file path.
pub fn write_filename(path: impl AsRef<Path>, m: &mut MobiData) -> Result<()> {
    let mut file = File::create(path)?;
    write_file(&mut file, m)
}

/// Write a `MobiData` document into a `Vec<u8>`.
pub fn write_to_vec(m: &mut MobiData) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    write_file(&mut out, m)?;
    Ok(out)
}

/// Write a `MobiData` document to any `Write` destination.
pub fn write_file<W: Write>(writer: &mut W, m: &mut MobiData) -> Result<()> {
    if m.ph.is_none() || m.rec.is_empty() {
        return Err(MobiError::InitFailed);
    }

    // Update Record 0 (and KF8 Record 0 if hybrid)
    if m.is_hybrid() && m.next.is_some() {
        let kf8_boundary = m.kf8_boundary_offset as usize;
        if m.use_kf8 {
            // Active is KF8, next is KF7
            update_record0_current(m, kf8_boundary + 1)?;
            m.swap_mobidata();
            update_record0_current(m, 0)?;
            m.swap_mobidata();
        } else {
            // Active is KF7, next is KF8
            update_record0_current(m, 0)?;
            m.swap_mobidata();
            update_record0_current(m, kf8_boundary + 1)?;
            m.swap_mobidata();
        }
    } else {
        update_record0_current(m, 0)?;
    }

    // Serialize PDB header
    let rec_count = m.rec.len();
    if rec_count == 0 || rec_count > u16::MAX as usize {
        return Err(MobiError::corrupt("Invalid record count"));
    }
    if let Some(ph) = m.ph.as_mut() {
        ph.rec_count = rec_count as u16;
    }

    let ph_buf = serialize_pdbheader(m.ph.as_ref().ok_or(MobiError::InitFailed)?)?;
    writer
        .write_all(&ph_buf)
        .map_err(|_| MobiError::WriteFailed)?;

    // Serialize record info list
    let mut offset = PALMDB_HEADER_LEN + 8 * rec_count + 2;
    let mut list_buf = Vec::with_capacity(8 * rec_count + 2);
    for (i, rec) in m.rec.iter_mut().enumerate() {
        if offset > u32::MAX as usize {
            return Err(MobiError::corrupt("File offset exceeds 32-bit limit"));
        }
        rec.offset = offset as u32;
        list_buf.extend_from_slice(&rec.offset.to_be_bytes());
        offset += rec.data.len();
        list_buf.push(rec.attributes);
        let uid = (2 * i) as u32;
        rec.uid = uid;
        list_buf.push(((uid >> 16) & 0xff) as u8);
        list_buf.extend_from_slice(&((uid & 0xffff) as u16).to_be_bytes());
    }
    list_buf.extend_from_slice(&[0u8, 0u8]);
    writer
        .write_all(&list_buf)
        .map_err(|_| MobiError::WriteFailed)?;

    // Write record payloads
    for rec in &m.rec {
        writer
            .write_all(&rec.data)
            .map_err(|_| MobiError::WriteFailed)?;
    }
    Ok(())
}

fn serialize_pdbheader(ph: &PdbHeader) -> Result<Vec<u8>> {
    let mut buf = MobiBuffer::with_len(PALMDB_HEADER_LEN);
    let name_bytes = ph.name.as_bytes();
    let copy_len = name_bytes.len().min(PALMDB_NAME_SIZE_MAX);
    buf.add_raw(&name_bytes[..copy_len])?;
    buf.add_zeros(PALMDB_NAME_SIZE_MAX - copy_len)?;
    buf.add16(ph.attributes)?;
    buf.add16(ph.version)?;
    buf.add32(ph.ctime)?;
    buf.add32(ph.mtime)?;
    buf.add32(ph.btime)?;
    buf.add32(ph.mod_num)?;
    buf.add32(ph.appinfo_offset)?;
    buf.add32(ph.sortinfo_offset)?;
    buf.add_raw(&ph.db_type)?;
    buf.add_raw(&ph.creator)?;
    buf.add32(ph.uid)?;
    buf.add32(ph.next_rec)?;
    buf.add16(ph.rec_count)?;
    Ok(buf.data)
}

fn update_record0_current(m: &mut MobiData, seqnumber: usize) -> Result<()> {
    let rh = m.rh.as_ref().ok_or(MobiError::InitFailed)?.clone();
    let mut padding = MOBI_RECORD0_PADDING;
    if !m.exists_mobiheader() {
        padding = 0;
    } else if m.get_fileversion() < 8 {
        padding -= 12;
    }
    let exthsize = m.get_exthsize();
    let drmsize = m.get_drmsize();
    let fullname_bytes =
        m.mh.as_ref()
            .and_then(|mh| {
                mh.full_name_raw
                    .as_deref()
                    .or_else(|| mh.full_name.as_deref().map(str::as_bytes))
            })
            .unwrap_or(&[])
            .to_vec();
    let maxlen = RECORD0_HEADER_LEN
        + MOBI_HEADER_MAXLEN
        + exthsize as usize
        + drmsize as usize
        + MOBI_TITLE_SIZEMAX
        + padding
        + fullname_bytes.len();
    let mut buf = MobiBuffer::with_len(maxlen);

    buf.add16(rh.compression_type)?;
    buf.add_zeros(2)?;
    buf.add32(rh.text_length)?;
    buf.add16(rh.text_record_count)?;
    buf.add16(rh.text_record_size)?;
    buf.add16(rh.encryption_type)?;
    buf.add16(rh.unknown1)?;

    if m.mh.is_some() {
        serialize_mobiheader(&mut buf, m, exthsize, drmsize, &fullname_bytes)?;
        if !m.eh.is_empty() {
            serialize_extheader(&mut buf, &m.eh)?;
        }
        if rh.encryption_type == MOBI_ENCRYPTION_V1 {
            crate::encryption::drm_serialize_v1(&mut buf, m)?;
        } else if rh.encryption_type == MOBI_ENCRYPTION_V2 {
            crate::encryption::drm_serialize_v2(&mut buf, m)?;
        }
        if let Some(ref mh) = m.mh
            && let Some(fn_off) = mh.full_name_offset
        {
            let copy_len = fullname_bytes.len().min(MOBI_TITLE_SIZEMAX);
            buf.set_pos(fn_off as usize)?;
            buf.add_raw(&fullname_bytes[..copy_len])?;
        }
    } else if rh.encryption_type == MOBI_ENCRYPTION_V1 {
        crate::encryption::drm_serialize_v1(&mut buf, m)?;
        buf.set_pos(14 + drmsize as usize)?;
    }

    buf.add_zeros(padding)?;
    let final_len = buf.offset;
    let rec = m
        .rec
        .get_mut(seqnumber)
        .ok_or_else(|| MobiError::corrupt("Record 0 index out of bounds"))?;
    rec.data = buf.data[..final_len].to_vec();
    Ok(())
}

fn serialize_mobiheader(
    buf: &mut MobiBuffer,
    m: &mut MobiData,
    exthsize: u32,
    drmsize: u32,
    fullname_bytes: &[u8],
) -> Result<()> {
    let mh = m.mh.as_mut().ok_or(MobiError::InitFailed)?;
    let rh_enc = m.rh.as_ref().map(|r| r.encryption_type).unwrap_or(0);
    let buffer_init = buf.offset;
    buf.add_raw(&mh.mobi_magic)?;
    let length_offset = buf.offset;
    buf.add32(0)?; // placeholder for header_length

    let mut name_offset: Option<usize> = None;
    let mut drm_offset_pos: Option<usize> = None;
    let mut is_kf8 = false;

    'fields: {
        let Some(v) = mh.mobi_type else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.text_encoding else {
            break 'fields;
        };
        buf.add32(v as u32)?;
        let Some(v) = mh.uid else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.version else { break 'fields };
        buf.add32(v)?;
        if v == 8 {
            is_kf8 = true;
        }
        let Some(v) = mh.orth_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.infl_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.names_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.keys_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra0_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra1_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra2_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra3_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra4_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.extra5_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.non_text_index else {
            break 'fields;
        };
        buf.add32(v)?;
        if mh.full_name.is_some() || mh.full_name_raw.is_some() {
            name_offset = Some(buf.offset);
            buf.add32(MOBI_NOTSET)?;
            buf.add32(0)?;
        } else {
            break 'fields;
        }
        let Some(v) = mh.locale else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.dict_input_lang else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.dict_output_lang else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.min_version else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.image_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.huff_rec_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.huff_rec_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.datp_rec_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.datp_rec_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.exth_flags else {
            break 'fields;
        };
        buf.add32(v)?;
        buf.add_zeros(32)?;
        let Some(v) = mh.unknown6 else { break 'fields };
        buf.add32(v)?;
        if let Some(v) = mh.drm_offset {
            drm_offset_pos = Some(buf.offset);
            buf.add32(v)?;
        } else {
            break 'fields;
        }
        let Some(v) = mh.drm_count else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.drm_size else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.drm_flags else { break 'fields };
        buf.add32(v)?;
        buf.add_zeros(8)?;
        if is_kf8 {
            let Some(v) = mh.fdst_index else {
                break 'fields;
            };
            buf.add32(v)?;
        } else {
            let Some(v) = mh.first_text_index else {
                break 'fields;
            };
            buf.add16(v)?;
            let Some(v) = mh.last_text_index else {
                break 'fields;
            };
            buf.add16(v)?;
        }
        let Some(v) = mh.fdst_section_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.fcis_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.fcis_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.flis_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.flis_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.unknown10 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.unknown11 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.srcs_index else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.srcs_count else {
            break 'fields;
        };
        buf.add32(v)?;
        let Some(v) = mh.unknown12 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.unknown13 else { break 'fields };
        buf.add32(v)?;
        buf.add_zeros(2)?;
        let Some(v) = mh.extra_flags else {
            break 'fields;
        };
        buf.add16(v)?;
        let Some(v) = mh.ncx_index else { break 'fields };
        buf.add32(v)?;
        if is_kf8 {
            let Some(v) = mh.fragment_index else {
                break 'fields;
            };
            buf.add32(v)?;
            let Some(v) = mh.skeleton_index else {
                break 'fields;
            };
            buf.add32(v)?;
        } else {
            let Some(v) = mh.unknown14 else { break 'fields };
            buf.add32(v)?;
            let Some(v) = mh.unknown15 else { break 'fields };
            buf.add32(v)?;
        }
        let Some(v) = mh.datp_index else {
            break 'fields;
        };
        buf.add32(v)?;
        if is_kf8 {
            let Some(v) = mh.guide_index else {
                break 'fields;
            };
            buf.add32(v)?;
        } else {
            let Some(v) = mh.unknown16 else { break 'fields };
            buf.add32(v)?;
        }
        let Some(v) = mh.unknown17 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.unknown18 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.unknown19 else { break 'fields };
        buf.add32(v)?;
        let Some(v) = mh.unknown20 else { break 'fields };
        buf.add32(v)?;
    }

    let headersize = (buf.offset - buffer_init) as u32;
    let saved_offset = buf.offset;

    buf.set_pos(length_offset)?;
    buf.add32(headersize)?;
    mh.header_length = Some(headersize);

    let mut actual_drmsize = 0u32;
    if rh_enc == MOBI_ENCRYPTION_V2 && mh.drm_size.unwrap_or(0) > 0 && mh.drm_offset.is_some() {
        actual_drmsize = drmsize;
        let new_drm_off = RECORD0_HEADER_LEN as u32 + headersize + exthsize;
        mh.drm_offset = Some(new_drm_off);
        if let Some(pos) = drm_offset_pos {
            buf.set_pos(pos)?;
            buf.add32(new_drm_off)?;
        }
    } else if rh_enc == MOBI_ENCRYPTION_V1 {
        actual_drmsize = drmsize;
    }

    if let Some(pos) = name_offset {
        let fn_off = RECORD0_HEADER_LEN as u32 + headersize + exthsize + actual_drmsize;
        let fn_len = fullname_bytes.len().min(MOBI_TITLE_SIZEMAX) as u32;
        buf.set_pos(pos)?;
        buf.add32(fn_off)?;
        buf.add32(fn_len)?;
        mh.full_name_offset = Some(fn_off);
        mh.full_name_length = Some(fn_len);
    }

    buf.set_pos(saved_offset)?;
    Ok(())
}

fn serialize_extheader(buf: &mut MobiBuffer, eh: &[ExthHeader]) -> Result<()> {
    buf.add_raw(EXTH_MAGIC)?;
    let length_offset = buf.offset;
    let mut length: usize = 12;
    buf.add32(0)?;
    let count_offset = buf.offset;
    buf.add32(0)?;
    for rec in eh {
        let size = rec.data.len() + 8;
        length += size;
        buf.add32(rec.tag)?;
        buf.add32(size as u32)?;
        buf.add_raw(&rec.data)?;
    }
    let padding_size = length % 4;
    length += padding_size;
    buf.add_zeros(padding_size)?;

    let saved = buf.offset;
    buf.set_pos(length_offset)?;
    buf.add32(length as u32)?;
    buf.set_pos(count_offset)?;
    buf.add32(eh.len() as u32)?;
    buf.set_pos(saved)?;
    Ok(())
}
