//! PalmDOC LZ77 and HUFF/CDIC decompression ported from libmobi `compression.c`.

use crate::buffer::{BufferRef, MobiBuffer};
use crate::error::{MobiError, Result};
use crate::types::{
    CDIC_HEADER_LEN, CDIC_RECORD_MAXCNT, HUFF_CODELEN_MAX, HUFF_HEADER_LEN, HUFF_RECORD_MINSIZE,
};

pub const MOBI_HUFFMAN_MAXDEPTH: usize = 20;
pub const HUFF_CODETABLE_SIZE: usize = 33;

/// Parsed data from HUFF and CDIC records needed to unpack huffman-compressed text.
#[derive(Debug, Clone)]
pub struct HuffCdic {
    pub index_count: usize,
    pub index_read: usize,
    pub code_length: usize,
    pub table1: [u32; 256],
    pub mincode_table: [u32; HUFF_CODETABLE_SIZE],
    pub maxcode_table: [u32; HUFF_CODETABLE_SIZE],
    pub symbol_offsets: Vec<u16>,
    /// Raw symbol slices owned per CDIC record (starting at symbol data offset).
    pub symbols: Vec<Vec<u8>>,
}

impl Default for HuffCdic {
    fn default() -> Self {
        Self::new()
    }
}

impl HuffCdic {
    pub fn new() -> Self {
        Self {
            index_count: 0,
            index_read: 0,
            code_length: 0,
            table1: [0u32; 256],
            mincode_table: [0u32; HUFF_CODETABLE_SIZE],
            maxcode_table: [0u32; HUFF_CODETABLE_SIZE],
            symbol_offsets: Vec::new(),
            symbols: Vec::new(),
        }
    }

    /// Parse HUFF record data (ported from `mobi_parse_huff` in `read.c`).
    pub fn parse_huff(&mut self, data: &[u8]) -> Result<()> {
        if data.len() < HUFF_RECORD_MINSIZE {
            return Err(MobiError::corrupt("HUFF record too short"));
        }
        let mut buf = BufferRef::new(data);
        if !buf.match_magic(b"HUFF") {
            return Err(MobiError::corrupt("HUFF magic not found"));
        }
        buf.seek(4)?;
        let header_length = buf.get32()? as usize;
        if header_length != HUFF_HEADER_LEN {
            return Err(MobiError::corrupt("Wrong HUFF header length"));
        }
        let data1_offset = buf.get32()? as usize;
        let data2_offset = buf.get32()? as usize;
        if data1_offset.saturating_add(256 * 4) > data.len() {
            return Err(MobiError::corrupt("HUFF table1 out of bounds"));
        }
        buf.set_pos(data1_offset)?;
        for slot in &mut self.table1 {
            *slot = buf.get32()?;
        }
        if data2_offset.saturating_add(64 * 4) > data.len() {
            return Err(MobiError::corrupt("HUFF table2 out of bounds"));
        }
        buf.set_pos(data2_offset)?;
        self.mincode_table[0] = 0;
        self.maxcode_table[0] = 0xffff_ffff;
        for codelen in 1..HUFF_CODETABLE_SIZE {
            let mincode = buf.get32()?;
            let maxcode = buf.get32()?;
            let shift = 32 - codelen;
            self.mincode_table[codelen] = mincode << shift;
            self.maxcode_table[codelen] = ((maxcode.wrapping_add(1)) << shift).wrapping_sub(1);
        }
        Ok(())
    }

    /// Parse a single CDIC record (ported from `mobi_parse_cdic` in `read.c`).
    pub fn parse_cdic(&mut self, data: &[u8], _cdic_num: usize) -> Result<()> {
        if data.len() < CDIC_HEADER_LEN {
            return Err(MobiError::corrupt("CDIC record too short"));
        }
        let mut buf = BufferRef::new(data);
        if !buf.match_magic(b"CDIC") {
            return Err(MobiError::corrupt("CDIC magic not found"));
        }
        buf.seek(4)?;
        let header_length = buf.get32()? as usize;
        if header_length != CDIC_HEADER_LEN {
            return Err(MobiError::corrupt("Wrong CDIC header length"));
        }
        let index_count = buf.get32()? as usize;
        let code_length = buf.get32()? as usize;
        if code_length == 0 || code_length > HUFF_CODELEN_MAX {
            return Err(MobiError::corrupt("CDIC code length out of range"));
        }
        if index_count == 0 || index_count > (1usize << HUFF_CODELEN_MAX) * CDIC_RECORD_MAXCNT {
            return Err(MobiError::corrupt("CDIC index count out of range"));
        }
        if self.code_length != 0 && self.code_length != code_length {
            return Err(MobiError::corrupt("CDIC code length mismatch"));
        }
        if self.index_count == 0 {
            self.index_count = index_count;
            self.code_length = code_length;
            self.symbol_offsets = Vec::with_capacity(index_count.min(4096));
        }
        let mut read_count = index_count.saturating_sub(self.index_read);
        let max_per_cdic = 1usize << code_length;
        if read_count > max_per_cdic {
            read_count = max_per_cdic;
        }
        let sym_start = buf.offset;
        if sym_start.saturating_add(read_count.saturating_mul(2)) > data.len() {
            return Err(MobiError::corrupt("CDIC symbol offsets out of bounds"));
        }
        for _ in 0..read_count {
            self.symbol_offsets.push(buf.get16()?);
        }
        self.symbols.push(data[sym_start..].to_vec());
        self.index_read += read_count;
        Ok(())
    }
}

/// Decompress PalmDOC LZ77 compressed data into `out` (returns bytes written).
pub fn decompress_lz77(input: &[u8], max_out: usize) -> Result<Vec<u8>> {
    let mut buf_in = BufferRef::new(input);
    let mut out = Vec::with_capacity(max_out.min(input.len().saturating_mul(4)));
    while !buf_in.is_eof() {
        let byte = buf_in.get8()?;
        if byte >= 0xc0 {
            // byte pair: space + char
            if out.len() + 2 > max_out {
                return Err(MobiError::BufferEnd);
            }
            out.push(b' ');
            out.push(byte ^ 0x80);
        } else if byte >= 0x80 {
            // length, distance pair
            let next = buf_in.get8()?;
            let distance = (((usize::from(byte) << 8) | usize::from(next)) >> 3) & 0x7ff;
            let length = usize::from(next & 0x07) + 3;
            if distance == 0 || distance > out.len() {
                return Err(MobiError::BufferEnd);
            }
            if out.len() + length > max_out {
                return Err(MobiError::BufferEnd);
            }
            for _ in 0..length {
                let b = out[out.len() - distance];
                out.push(b);
            }
        } else if byte >= 0x09 {
            if out.len() + 1 > max_out {
                return Err(MobiError::BufferEnd);
            }
            out.push(byte);
        } else if byte >= 0x01 {
            let count = usize::from(byte);
            let slice = buf_in.get_slice(count)?;
            if out.len() + count > max_out {
                return Err(MobiError::BufferEnd);
            }
            out.extend_from_slice(slice);
        } else {
            if out.len() + 1 > max_out {
                return Err(MobiError::BufferEnd);
            }
            out.push(0);
        }
    }
    Ok(out)
}

#[inline]
fn fill64(buf: &mut BufferRef<'_>) -> u64 {
    let mut val: u64 = 0;
    let remaining = buf.data.len().saturating_sub(buf.offset);
    let n = remaining.min(8);
    for i in 0..n {
        val |= u64::from(buf.data[buf.offset + i]) << ((7 - i) * 8);
    }
    buf.offset = buf.offset.saturating_add(4);
    val
}

fn decompress_huffman_internal(
    buf_out: &mut Vec<u8>,
    max_out: usize,
    buf_in: &mut BufferRef<'_>,
    huffcdic: &HuffCdic,
    depth: usize,
) -> Result<()> {
    if depth > MOBI_HUFFMAN_MAXDEPTH {
        return Err(MobiError::corrupt("Too many levels of HUFF/CDIC recursion"));
    }
    let mut bitcount: i32 = 32;
    let mut bitsleft: i64 = (buf_in.maxlen() as i64) * 8;
    let mut buffer = fill64(buf_in);
    loop {
        if bitcount <= 0 {
            bitcount += 32;
            buffer = fill64(buf_in);
        }
        let code = ((buffer >> bitcount) & 0xffff_ffff) as u32;
        let t1 = huffcdic.table1[(code >> 24) as usize];
        let mut code_length = (t1 & 0x1f) as usize;
        if code_length == 0 || code_length > 32 {
            return Err(MobiError::corrupt("Invalid HUFF code length"));
        }
        let mut maxcode = if code_length == 32 {
            (t1 >> 8).wrapping_add(1).wrapping_sub(1)
        } else {
            ((t1 >> 8).wrapping_add(1) << (32 - code_length)).wrapping_sub(1)
        };
        if (t1 & 0x80) == 0 {
            while code < huffcdic.mincode_table[code_length] {
                code_length += 1;
                if code_length >= HUFF_CODETABLE_SIZE {
                    return Err(MobiError::corrupt("Wrong offset to HUFF mincode table"));
                }
            }
            maxcode = huffcdic.maxcode_table[code_length];
        }
        bitcount -= code_length as i32;
        bitsleft -= code_length as i64;
        if bitsleft < 0 {
            break;
        }
        let shift = 32 - code_length;
        let index = if shift >= 32 {
            0usize
        } else {
            (maxcode.wrapping_sub(code) >> shift) as usize
        };
        if index >= huffcdic.index_count || index >= huffcdic.symbol_offsets.len() {
            return Err(MobiError::corrupt("Wrong HUFF symbol offsets index"));
        }
        let cdic_index = index >> huffcdic.code_length;
        let sym_buf = huffcdic
            .symbols
            .get(cdic_index)
            .ok_or_else(|| MobiError::corrupt("CDIC record index out of bounds"))?;
        let offset = usize::from(huffcdic.symbol_offsets[index]);
        if offset + 2 > sym_buf.len() {
            return Err(MobiError::corrupt("CDIC symbol length out of bounds"));
        }
        let raw_len = (usize::from(sym_buf[offset]) << 8) | usize::from(sym_buf[offset + 1]);
        let is_decompressed = (raw_len >> 15) != 0;
        let symbol_length = raw_len & 0x7fff;
        let sym_end = offset
            .checked_add(2)
            .and_then(|s| s.checked_add(symbol_length))
            .ok_or_else(|| MobiError::corrupt("CDIC symbol overflow"))?;
        if sym_end > sym_buf.len() {
            return Err(MobiError::corrupt("CDIC symbol data out of bounds"));
        }
        let sym_slice = &sym_buf[offset + 2..sym_end];
        if is_decompressed {
            if buf_out.len() + symbol_length > max_out {
                return Err(MobiError::BufferEnd);
            }
            buf_out.extend_from_slice(sym_slice);
        } else {
            let mut sub_in = BufferRef::new(sym_slice);
            decompress_huffman_internal(buf_out, max_out, &mut sub_in, huffcdic, depth + 1)?;
        }
    }
    Ok(())
}

/// Decompress HUFF/CDIC compressed text record.
pub fn decompress_huffman(input: &[u8], max_out: usize, huffcdic: &HuffCdic) -> Result<Vec<u8>> {
    let mut buf_in = BufferRef::new(input);
    let mut out = Vec::with_capacity(max_out.min(4096));
    decompress_huffman_internal(&mut out, max_out, &mut buf_in, huffcdic, 0)?;
    Ok(out)
}

/// Decompress PalmDOC LZ77 into an existing `MobiBuffer` (legacy convenience).
pub fn decompress_lz77_into(out: &mut MobiBuffer, input: &[u8]) -> Result<usize> {
    let data = decompress_lz77(input, out.remaining())?;
    let len = data.len();
    out.add_raw(&data)?;
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lz77_basic() {
        // literal "abc", space+'d' (0xc0 | b'd' = 0xe4), back-reference dist=5 len=3 (0x8028), literal 2 bytes "XY", NUL
        let input = [
            0x03, b'a', b'b', b'c', 0xe4, 0x80, 0x28, 0x02, b'X', b'Y', 0x00,
        ];
        let out = decompress_lz77(&input, 64).unwrap();
        assert_eq!(out, b"abc dabcXY\0");
    }

    #[test]
    fn test_parse_cdic_rejects_huge_index_count() {
        let mut data = Vec::new();
        data.extend_from_slice(b"CDIC");
        data.extend_from_slice(&(CDIC_HEADER_LEN as u32).to_be_bytes());
        data.extend_from_slice(&u32::MAX.to_be_bytes()); // huge index_count
        data.extend_from_slice(&4u32.to_be_bytes()); // code_length
        let mut hc = HuffCdic::new();
        assert!(hc.parse_cdic(&data, 0).is_err());
    }
}
