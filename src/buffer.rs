//! Big-endian buffer reader and writer ported from libmobi `buffer.c`.

use crate::error::{MobiError, Result};

/// Read-only or read/write big-endian byte buffer with checked bounds.
#[derive(Debug, Clone)]
pub struct MobiBuffer {
    pub data: Vec<u8>,
    pub offset: usize,
    pub maxlen: usize,
}

impl MobiBuffer {
    /// Allocate a zero-initialized writable buffer of `len` bytes.
    pub fn with_len(len: usize) -> Self {
        Self {
            data: vec![0u8; len],
            offset: 0,
            maxlen: len,
        }
    }

    /// Wrap an existing `Vec<u8>` buffer.
    pub fn from_vec(data: Vec<u8>) -> Self {
        let maxlen = data.len();
        Self {
            data,
            offset: 0,
            maxlen,
        }
    }

    /// Create a buffer by copying a byte slice.
    pub fn from_slice(data: &[u8]) -> Self {
        Self::from_vec(data.to_vec())
    }

    /// Resize the buffer, truncating offset if needed.
    pub fn resize(&mut self, newlen: usize) {
        self.data.resize(newlen, 0);
        self.maxlen = newlen;
        if self.offset > newlen {
            self.offset = newlen;
        }
    }

    pub fn remaining(&self) -> usize {
        self.maxlen.saturating_sub(self.offset)
    }

    pub fn is_eof(&self) -> bool {
        self.offset >= self.maxlen
    }

    pub fn add8(&mut self, val: u8) -> Result<()> {
        let end = self.offset.checked_add(1).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        self.data[self.offset] = val;
        self.offset = end;
        Ok(())
    }

    pub fn add16(&mut self, val: u16) -> Result<()> {
        let end = self.offset.checked_add(2).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let bytes = val.to_be_bytes();
        self.data[self.offset..end].copy_from_slice(&bytes);
        self.offset = end;
        Ok(())
    }

    pub fn add32(&mut self, val: u32) -> Result<()> {
        let end = self.offset.checked_add(4).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let bytes = val.to_be_bytes();
        self.data[self.offset..end].copy_from_slice(&bytes);
        self.offset = end;
        Ok(())
    }

    pub fn add_raw(&mut self, src: &[u8]) -> Result<()> {
        let end = self
            .offset
            .checked_add(src.len())
            .ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        self.data[self.offset..end].copy_from_slice(src);
        self.offset = end;
        Ok(())
    }

    pub fn add_string(&mut self, s: &str) -> Result<()> {
        self.add_raw(s.as_bytes())
    }

    pub fn add_zeros(&mut self, count: usize) -> Result<()> {
        let end = self.offset.checked_add(count).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        for b in &mut self.data[self.offset..end] {
            *b = 0;
        }
        self.offset = end;
        Ok(())
    }

    pub fn get8(&mut self) -> Result<u8> {
        let end = self.offset.checked_add(1).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let val = self.data[self.offset];
        self.offset = end;
        Ok(val)
    }

    pub fn get16(&mut self) -> Result<u16> {
        let end = self.offset.checked_add(2).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let val = u16::from_be_bytes([self.data[self.offset], self.data[self.offset + 1]]);
        self.offset = end;
        Ok(val)
    }

    pub fn get32(&mut self) -> Result<u32> {
        let end = self.offset.checked_add(4).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let val = u32::from_be_bytes([
            self.data[self.offset],
            self.data[self.offset + 1],
            self.data[self.offset + 2],
            self.data[self.offset + 3],
        ]);
        self.offset = end;
        Ok(val)
    }

    pub fn get_opt16(&mut self) -> Option<u16> {
        self.get16().ok()
    }

    pub fn get_opt32(&mut self) -> Option<u32> {
        self.get32().ok()
    }

    /// Reads variable length value forward (max 4 bytes, stops when bit 7 is set).
    /// Returns `(value, bytes_read)`.
    pub fn get_varlen(&mut self) -> Result<(u32, usize)> {
        self.get_varlen_internal(1)
    }

    /// Reads variable length value backwards (max 4 bytes, stops when bit 7 is set).
    /// Note: matches libmobi limitation — does not read index 0 to avoid underflow.
    /// Returns `(value, bytes_read)`.
    pub fn get_varlen_dec(&mut self) -> Result<(u32, usize)> {
        self.get_varlen_internal(-1)
    }

    fn get_varlen_internal(&mut self, direction: i32) -> Result<(u32, usize)> {
        let mut has_stop = false;
        let mut val: u32 = 0;
        let mut byte_count: usize = 0;
        let max_count = if direction == 1 {
            self.maxlen.saturating_sub(self.offset)
        } else {
            self.offset
        };
        if self.offset < self.maxlen && max_count > 0 {
            let max_count = max_count.min(4);
            let mut shift: u32 = 0;
            let mut pos = self.offset;
            loop {
                let byte = self.data[pos];
                if direction == 1 {
                    val = (val << 7) | u32::from(byte & 0x7f);
                    pos = pos.saturating_add(1);
                } else {
                    val |= u32::from(byte & 0x7f) << shift;
                    shift += 7;
                    pos = pos.saturating_sub(1);
                }
                byte_count += 1;
                has_stop = (byte & 0x80) != 0;
                if has_stop || byte_count >= max_count {
                    break;
                }
            }
        }
        if !has_stop {
            return Err(MobiError::BufferEnd);
        }
        self.offset = if direction == 1 {
            self.offset + byte_count
        } else {
            self.offset - byte_count
        };
        Ok((val, byte_count))
    }

    pub fn get_raw(&mut self, len: usize) -> Result<Vec<u8>> {
        let end = self.offset.checked_add(len).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let out = self.data[self.offset..end].to_vec();
        self.offset = end;
        Ok(out)
    }

    pub fn get_raw_into(&mut self, dst: &mut [u8]) -> Result<()> {
        let end = self
            .offset
            .checked_add(dst.len())
            .ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        dst.copy_from_slice(&self.data[self.offset..end]);
        self.offset = end;
        Ok(())
    }

    pub fn get_slice(&mut self, len: usize) -> Result<&[u8]> {
        let end = self.offset.checked_add(len).ok_or(MobiError::BufferEnd)?;
        if end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let s = &self.data[self.offset..end];
        self.offset = end;
        Ok(s)
    }

    /// Reads `len` bytes and converts lossily to `String`, stopping at first NUL byte.
    pub fn get_c_string(&mut self, len: usize) -> Result<String> {
        let slice = self.get_slice(len)?;
        let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        Ok(String::from_utf8_lossy(&slice[..nul]).into_owned())
    }

    /// Reads `len` bytes into a `Vec<u8>`, returning as raw bytes (for CP1252 or UTF-8).
    pub fn get_bytes(&mut self, len: usize) -> Result<Vec<u8>> {
        self.get_raw(len)
    }

    /// Move `len` bytes from `self.offset + offset` to `self.offset` (may overlap) and advance `offset`.
    pub fn move_bytes(&mut self, offset: isize, len: usize) -> Result<()> {
        let dst_end = self.offset.checked_add(len).ok_or(MobiError::BufferEnd)?;
        if dst_end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        let src_start = if offset >= 0 {
            self.offset
                .checked_add(offset as usize)
                .ok_or(MobiError::BufferEnd)?
        } else {
            let abs = offset.checked_abs().ok_or(MobiError::BufferEnd)? as usize;
            self.offset.checked_sub(abs).ok_or(MobiError::BufferEnd)?
        };
        let src_end = src_start.checked_add(len).ok_or(MobiError::BufferEnd)?;
        if src_end > self.maxlen {
            return Err(MobiError::BufferEnd);
        }
        self.data.copy_within(src_start..src_end, self.offset);
        self.offset = dst_end;
        Ok(())
    }

    pub fn match_magic(&self, magic: &[u8]) -> bool {
        self.match_magic_offset(magic, self.offset)
    }

    pub fn match_magic_offset(&self, magic: &[u8], offset: usize) -> bool {
        match offset.checked_add(magic.len()) {
            Some(end) if end <= self.maxlen => &self.data[offset..end] == magic,
            _ => false,
        }
    }

    pub fn seek(&mut self, diff: isize) -> Result<()> {
        if diff >= 0 {
            let new_pos = self
                .offset
                .checked_add(diff as usize)
                .ok_or(MobiError::BufferEnd)?;
            if new_pos <= self.maxlen {
                self.offset = new_pos;
                return Ok(());
            }
        } else {
            let abs = diff.checked_abs().ok_or(MobiError::BufferEnd)? as usize;
            if let Some(new_pos) = self.offset.checked_sub(abs) {
                self.offset = new_pos;
                return Ok(());
            }
        }
        Err(MobiError::BufferEnd)
    }

    pub fn set_pos(&mut self, pos: usize) -> Result<()> {
        if pos <= self.maxlen {
            self.offset = pos;
            Ok(())
        } else {
            Err(MobiError::BufferEnd)
        }
    }
}

/// Borrowed big-endian buffer reader (zero-copy) for hot parsing loops.
#[derive(Debug, Clone)]
pub struct BufferRef<'a> {
    pub data: &'a [u8],
    pub offset: usize,
}

impl<'a> BufferRef<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    pub fn maxlen(&self) -> usize {
        self.data.len()
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    pub fn is_eof(&self) -> bool {
        self.offset >= self.data.len()
    }

    pub fn get8(&mut self) -> Result<u8> {
        let end = self.offset.checked_add(1).ok_or(MobiError::BufferEnd)?;
        if end > self.data.len() {
            return Err(MobiError::BufferEnd);
        }
        let v = self.data[self.offset];
        self.offset = end;
        Ok(v)
    }

    pub fn get16(&mut self) -> Result<u16> {
        let end = self.offset.checked_add(2).ok_or(MobiError::BufferEnd)?;
        if end > self.data.len() {
            return Err(MobiError::BufferEnd);
        }
        let v = u16::from_be_bytes([self.data[self.offset], self.data[self.offset + 1]]);
        self.offset = end;
        Ok(v)
    }

    pub fn get32(&mut self) -> Result<u32> {
        let end = self.offset.checked_add(4).ok_or(MobiError::BufferEnd)?;
        if end > self.data.len() {
            return Err(MobiError::BufferEnd);
        }
        let v = u32::from_be_bytes([
            self.data[self.offset],
            self.data[self.offset + 1],
            self.data[self.offset + 2],
            self.data[self.offset + 3],
        ]);
        self.offset = end;
        Ok(v)
    }

    pub fn get_slice(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.offset.checked_add(len).ok_or(MobiError::BufferEnd)?;
        if end > self.data.len() {
            return Err(MobiError::BufferEnd);
        }
        let s = &self.data[self.offset..end];
        self.offset = end;
        Ok(s)
    }

    pub fn get_varlen(&mut self) -> Result<(u32, usize)> {
        self.get_varlen_internal(1)
    }

    pub fn get_varlen_dec(&mut self) -> Result<(u32, usize)> {
        self.get_varlen_internal(-1)
    }

    fn get_varlen_internal(&mut self, direction: i32) -> Result<(u32, usize)> {
        let mut has_stop = false;
        let mut val: u32 = 0;
        let mut byte_count: usize = 0;
        let max_count = if direction == 1 {
            self.data.len().saturating_sub(self.offset)
        } else {
            self.offset
        };
        if self.offset < self.data.len() && max_count > 0 {
            let max_count = max_count.min(4);
            let mut shift: u32 = 0;
            let mut pos = self.offset;
            loop {
                let byte = self.data[pos];
                if direction == 1 {
                    val = (val << 7) | u32::from(byte & 0x7f);
                    pos = pos.saturating_add(1);
                } else {
                    val |= u32::from(byte & 0x7f) << shift;
                    shift += 7;
                    pos = pos.saturating_sub(1);
                }
                byte_count += 1;
                has_stop = (byte & 0x80) != 0;
                if has_stop || byte_count >= max_count {
                    break;
                }
            }
        }
        if !has_stop {
            return Err(MobiError::BufferEnd);
        }
        self.offset = if direction == 1 {
            self.offset + byte_count
        } else {
            self.offset - byte_count
        };
        Ok((val, byte_count))
    }

    pub fn match_magic(&self, magic: &[u8]) -> bool {
        self.match_magic_offset(magic, self.offset)
    }

    pub fn match_magic_offset(&self, magic: &[u8], offset: usize) -> bool {
        match offset.checked_add(magic.len()) {
            Some(end) if end <= self.data.len() => &self.data[offset..end] == magic,
            _ => false,
        }
    }

    pub fn seek(&mut self, diff: isize) -> Result<()> {
        if diff >= 0 {
            let new_pos = self
                .offset
                .checked_add(diff as usize)
                .ok_or(MobiError::BufferEnd)?;
            if new_pos <= self.data.len() {
                self.offset = new_pos;
                return Ok(());
            }
        } else {
            let abs = diff.checked_abs().ok_or(MobiError::BufferEnd)? as usize;
            if let Some(new_pos) = self.offset.checked_sub(abs) {
                self.offset = new_pos;
                return Ok(());
            }
        }
        Err(MobiError::BufferEnd)
    }

    pub fn set_pos(&mut self, pos: usize) -> Result<()> {
        if pos <= self.data.len() {
            self.offset = pos;
            Ok(())
        } else {
            Err(MobiError::BufferEnd)
        }
    }
}

/// Find the first occurrence of `needle` in `haystack`.
pub fn memmatch(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varlen_forward_and_backward() {
        // [0x00, 0x81] => (0 << 7) | 1 = 1 (2 bytes)
        let mut b = MobiBuffer::from_slice(&[0x00, 0x81]);
        assert_eq!(b.get_varlen().unwrap(), (1, 2));
        b.set_pos(0).unwrap();
        // 0x01, 0x82 => (1 << 7) | 2 = 130 (2 bytes)
        let mut b2 = MobiBuffer::from_slice(&[0x01, 0x82]);
        assert_eq!(b2.get_varlen().unwrap(), (130, 2));

        // Backward: [0x00, 0x01, 0x82] starting at pos 2
        // Wait: libmobi backward varlen stops when bit 7 is set (MSB) on a byte going backwards:
        // trailing bytes have bit 7 clear? Actually in libmobi trailing extra size varlen has stop bit on FIRST byte:
        // e.g. [padding, 0x81, 0x02] -> going backwards from index 2: 0x02 (val=2, shift=7), 0x81 (val=2 | 128 = 130, stop!)
        let mut b3 = MobiBuffer::from_slice(&[0xaa, 0x81, 0x02]);
        b3.set_pos(2).unwrap();
        assert_eq!(b3.get_varlen_dec().unwrap(), (130, 2));
        assert_eq!(b3.offset, 0);
    }

    #[test]
    fn test_be_roundtrip() {
        let mut b = MobiBuffer::with_len(7);
        b.add8(0x12).unwrap();
        b.add16(0x3456).unwrap();
        b.add32(0x789abcde).unwrap();
        b.set_pos(0).unwrap();
        assert_eq!(b.get8().unwrap(), 0x12);
        assert_eq!(b.get16().unwrap(), 0x3456);
        assert_eq!(b.get32().unwrap(), 0x789abcde);
        assert!(b.get8().is_err());
    }
}
