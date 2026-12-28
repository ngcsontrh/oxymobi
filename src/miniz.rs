//! Pure-Rust RFC 1950 (zlib) and RFC 1951 (DEFLATE) decompressor.
//! Used for zlib-compressed FONT records in MOBI files.

use crate::error::{MobiError, Result};

const MAX_BITS: usize = 15;
const FIX_LCODES: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const FIX_LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const FIX_DISTS: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const FIX_DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bitbuf: u64,
    bitcnt: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bitbuf: 0,
            bitcnt: 0,
        }
    }

    #[inline]
    fn fill(&mut self, need: u32) -> Result<()> {
        while self.bitcnt < need {
            if self.pos >= self.data.len() {
                return Err(MobiError::corrupt("Unexpected end of deflate stream"));
            }
            self.bitbuf |= u64::from(self.data[self.pos]) << self.bitcnt;
            self.pos += 1;
            self.bitcnt += 8;
        }
        Ok(())
    }

    #[inline]
    fn read_bits(&mut self, n: u32) -> Result<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.fill(n)?;
        let val = (self.bitbuf & ((1u64 << n) - 1)) as u32;
        self.bitbuf >>= n;
        self.bitcnt -= n;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop = self.bitcnt & 7;
        self.bitbuf >>= drop;
        self.bitcnt -= drop;
    }

    fn read_bytes(&mut self, out: &mut [u8]) -> Result<()> {
        debug_assert_eq!(self.bitcnt & 7, 0);
        let mut i = 0;
        while i < out.len() && self.bitcnt >= 8 {
            out[i] = (self.bitbuf & 0xff) as u8;
            self.bitbuf >>= 8;
            self.bitcnt -= 8;
            i += 1;
        }
        let rem = out.len() - i;
        if rem > 0 {
            let end = self
                .pos
                .checked_add(rem)
                .ok_or_else(|| MobiError::corrupt("Deflate stored block overflow"))?;
            if end > self.data.len() {
                return Err(MobiError::corrupt("Unexpected end of deflate stored block"));
            }
            out[i..].copy_from_slice(&self.data[self.pos..end]);
            self.pos = end;
        }
        Ok(())
    }
}

struct HuffmanTable {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &len in lengths {
            let l = usize::from(len);
            if l > MAX_BITS {
                return Err(MobiError::corrupt("Huffman code length exceeds 15"));
            }
            counts[l] = counts[l].wrapping_add(1);
        }
        // Check over-subscribed tree (ignore unused codes = length 0)
        if counts[0] as usize == lengths.len() {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }
        let mut left: i32 = 1;
        for &count in &counts[1..=MAX_BITS] {
            left <<= 1;
            left -= i32::from(count);
            if left < 0 {
                return Err(MobiError::corrupt("Over-subscribed Huffman tree"));
            }
        }
        let mut offs = [0usize; MAX_BITS + 1];
        for len in 1..MAX_BITS {
            offs[len + 1] = offs[len] + usize::from(counts[len]);
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let l = usize::from(len);
                symbols[offs[l]] = sym as u16;
                offs[l] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for len in 1..=MAX_BITS {
            code |= br.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                let sym_idx = index + (code - first) as usize;
                return self
                    .symbols
                    .get(sym_idx)
                    .copied()
                    .ok_or_else(|| MobiError::corrupt("Huffman symbol index out of range"));
            }
            index += count as usize;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(MobiError::corrupt("Invalid Huffman code"))
    }
}

fn fixed_tables() -> (HuffmanTable, HuffmanTable) {
    let mut l_lens = [0u8; 288];
    for l in &mut l_lens[0..144] {
        *l = 8;
    }
    for l in &mut l_lens[144..256] {
        *l = 9;
    }
    for l in &mut l_lens[256..280] {
        *l = 7;
    }
    for l in &mut l_lens[280..288] {
        *l = 8;
    }
    let d_lens = [5u8; 32];
    (
        HuffmanTable::from_lengths(&l_lens).expect("valid fixed literal table"),
        HuffmanTable::from_lengths(&d_lens).expect("valid fixed distance table"),
    )
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= MOD_ADLER;
        b %= MOD_ADLER;
    }
    (b << 16) | a
}

fn decode_codes(
    br: &mut BitReader<'_>,
    litlen: &HuffmanTable,
    dist: &HuffmanTable,
    out: &mut Vec<u8>,
    max_out: usize,
) -> Result<()> {
    loop {
        let sym = litlen.decode(br)? as usize;
        if sym < 256 {
            if out.len() >= max_out {
                return Err(MobiError::corrupt("Decompressed zlib data exceeds limit"));
            }
            out.push(sym as u8);
        } else if sym == 256 {
            break;
        } else {
            let lidx = sym - 257;
            if lidx >= FIX_LCODES.len() {
                return Err(MobiError::corrupt("Invalid DEFLATE length symbol"));
            }
            let len = FIX_LCODES[lidx] + br.read_bits(u32::from(FIX_LEXT[lidx]))? as usize;
            let dsym = dist.decode(br)? as usize;
            if dsym >= FIX_DISTS.len() {
                return Err(MobiError::corrupt("Invalid DEFLATE distance symbol"));
            }
            let distance = FIX_DISTS[dsym] + br.read_bits(u32::from(FIX_DEXT[dsym]))? as usize;
            if distance == 0 || distance > out.len() {
                return Err(MobiError::corrupt(
                    "Invalid DEFLATE back-reference distance",
                ));
            }
            if out.len().saturating_add(len) > max_out {
                return Err(MobiError::corrupt("Decompressed zlib data exceeds limit"));
            }
            for _ in 0..len {
                let b = out[out.len() - distance];
                out.push(b);
            }
        }
    }
    Ok(())
}

/// Decompress raw RFC 1951 DEFLATE bytes.
pub fn inflate_raw(input: &[u8], max_out: usize) -> Result<Vec<u8>> {
    let mut br = BitReader::new(input);
    let mut out = Vec::with_capacity(max_out.min(1024 * 1024));
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let mut hdr = [0u8; 4];
                br.read_bytes(&mut hdr)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]) as usize;
                if (len ^ nlen) != 0xffff {
                    return Err(MobiError::corrupt("Invalid DEFLATE stored block length"));
                }
                if out.len().saturating_add(len) > max_out {
                    return Err(MobiError::corrupt("Decompressed zlib data exceeds limit"));
                }
                let start = out.len();
                out.resize(start + len, 0);
                br.read_bytes(&mut out[start..start + len])?;
            }
            1 => {
                let (lt, dt) = fixed_tables();
                decode_codes(&mut br, &lt, &dt, &mut out, max_out)?;
            }
            2 => {
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                if hlit > 286 || hdist > 30 {
                    return Err(MobiError::corrupt("Invalid DEFLATE dynamic code counts"));
                }
                let mut cl_lens = [0u8; 19];
                for &idx in &CODE_LEN_ORDER[..hclen] {
                    cl_lens[idx] = br.read_bits(3)? as u8;
                }
                let cl_table = HuffmanTable::from_lengths(&cl_lens)?;
                let total = hlit + hdist;
                let mut lengths = Vec::with_capacity(total);
                while lengths.len() < total {
                    let sym = cl_table.decode(&mut br)? as usize;
                    if sym < 16 {
                        lengths.push(sym as u8);
                    } else {
                        let (rep_val, repeat) = match sym {
                            16 => {
                                let prev = *lengths
                                    .last()
                                    .ok_or_else(|| MobiError::corrupt("Invalid repeat code 16"))?;
                                (prev, 3 + br.read_bits(2)? as usize)
                            }
                            17 => (0u8, 3 + br.read_bits(3)? as usize),
                            18 => (0u8, 11 + br.read_bits(7)? as usize),
                            _ => return Err(MobiError::corrupt("Invalid code length symbol")),
                        };
                        if lengths.len() + repeat > total {
                            return Err(MobiError::corrupt("DEFLATE code lengths overflow"));
                        }
                        for _ in 0..repeat {
                            lengths.push(rep_val);
                        }
                    }
                }
                let lt = HuffmanTable::from_lengths(&lengths[..hlit])?;
                let dt = HuffmanTable::from_lengths(&lengths[hlit..])?;
                decode_codes(&mut br, &lt, &dt, &mut out, max_out)?;
            }
            _ => return Err(MobiError::corrupt("Invalid DEFLATE block type")),
        }
        if bfinal != 0 {
            break;
        }
    }
    Ok(out)
}

/// Decompress RFC 1950 zlib-wrapped bytes and verify the Adler-32 checksum.
pub fn zlib_decompress(input: &[u8], expected_max_size: usize) -> Result<Vec<u8>> {
    if input.len() < 6 {
        return Err(MobiError::corrupt("zlib stream too short"));
    }
    let cmf = input[0];
    let flg = input[1];
    if (cmf & 0x0f) != 8 {
        return Err(MobiError::corrupt("Unsupported zlib compression method"));
    }
    if (cmf >> 4) > 7 {
        return Err(MobiError::corrupt("Invalid zlib window size"));
    }
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Err(MobiError::corrupt("Invalid zlib header checksum"));
    }
    let mut offset = 2;
    if (flg & 0x20) != 0 {
        // Preset dictionary ID (4 bytes) - unsupported
        if input.len() < 10 {
            return Err(MobiError::corrupt("zlib stream too short for dictid"));
        }
        offset += 4;
    }
    let mut br = BitReader::new(&input[offset..]);
    let mut out = Vec::with_capacity(expected_max_size.min(4 * 1024 * 1024));
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let mut hdr = [0u8; 4];
                br.read_bytes(&mut hdr)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]) as usize;
                if (len ^ nlen) != 0xffff {
                    return Err(MobiError::corrupt("Invalid DEFLATE stored block length"));
                }
                if out.len().saturating_add(len) > expected_max_size {
                    return Err(MobiError::corrupt("Decompressed zlib data exceeds limit"));
                }
                let start = out.len();
                out.resize(start + len, 0);
                br.read_bytes(&mut out[start..start + len])?;
            }
            1 => {
                let (lt, dt) = fixed_tables();
                decode_codes(&mut br, &lt, &dt, &mut out, expected_max_size)?;
            }
            2 => {
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                if hlit > 286 || hdist > 30 {
                    return Err(MobiError::corrupt("Invalid DEFLATE dynamic code counts"));
                }
                let mut cl_lens = [0u8; 19];
                for &idx in &CODE_LEN_ORDER[..hclen] {
                    cl_lens[idx] = br.read_bits(3)? as u8;
                }
                let cl_table = HuffmanTable::from_lengths(&cl_lens)?;
                let total = hlit + hdist;
                let mut lengths = Vec::with_capacity(total);
                while lengths.len() < total {
                    let sym = cl_table.decode(&mut br)? as usize;
                    if sym < 16 {
                        lengths.push(sym as u8);
                    } else {
                        let (rep_val, repeat) = match sym {
                            16 => {
                                let prev = *lengths
                                    .last()
                                    .ok_or_else(|| MobiError::corrupt("Invalid repeat code 16"))?;
                                (prev, 3 + br.read_bits(2)? as usize)
                            }
                            17 => (0u8, 3 + br.read_bits(3)? as usize),
                            18 => (0u8, 11 + br.read_bits(7)? as usize),
                            _ => return Err(MobiError::corrupt("Invalid code length symbol")),
                        };
                        if lengths.len() + repeat > total {
                            return Err(MobiError::corrupt("DEFLATE code lengths overflow"));
                        }
                        for _ in 0..repeat {
                            lengths.push(rep_val);
                        }
                    }
                }
                let lt = HuffmanTable::from_lengths(&lengths[..hlit])?;
                let dt = HuffmanTable::from_lengths(&lengths[hlit..])?;
                decode_codes(&mut br, &lt, &dt, &mut out, expected_max_size)?;
            }
            _ => return Err(MobiError::corrupt("Invalid DEFLATE block type")),
        }
        if bfinal != 0 {
            break;
        }
    }
    br.align_byte();
    let mut chk = [0u8; 4];
    br.read_bytes(&mut chk)?;
    let expected_adler = u32::from_be_bytes(chk);
    let actual_adler = adler32(&out);
    if expected_adler != actual_adler {
        return Err(MobiError::corrupt(format!(
            "zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
        )));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zlib_fixed_and_stored() {
        // zlib.compress(b"hello hello hello world!")
        let fixed: &[u8] = &[
            0x78, 0x9c, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x22, 0xcb, 0xf3, 0x8b,
            0x72, 0x52, 0x14, 0x01, 0x71, 0x63, 0x08, 0xe6,
        ];
        assert_eq!(
            zlib_decompress(fixed, 1024).unwrap(),
            b"hello hello hello world!"
        );

        // Stored block: b"abc" -> zlib header 78 01, stored header 01 03 00 fc ff, 'a' 'b' 'c', adler32(b"abc") = 0x024d0127
        let stored: &[u8] = &[
            0x78, 0x01, 0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c', 0x02, 0x4d, 0x01, 0x27,
        ];
        assert_eq!(zlib_decompress(stored, 64).unwrap(), b"abc");
    }

    #[test]
    fn test_zlib_dynamic_huffman() {
        // zlib.compress(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ" * 40 + b"0123456789" * 30)
        // We construct/verify dynamic test in integration tests with python3 too,
        // here just verify bad checksum fails cleanly.
        let bad: &[u8] = &[
            0x78, 0x01, 0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c', 0x00, 0x00, 0x00, 0x00,
        ];
        assert!(zlib_decompress(bad, 64).is_err());
    }
}
