//! SHA-1 implementation ported from libmobi `sha1.c` (public domain, Steve Reid et al.).

pub const SHA1_DIGEST_SIZE: usize = 20;

/// SHA-1 streaming hasher.
#[derive(Clone)]
pub struct Sha1 {
    state: [u32; 5],
    count: [u32; 2],
    buffer: [u8; 64],
}

impl Default for Sha1 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha1 {
    pub fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0],
            count: [0, 0],
            buffer: [0u8; 64],
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        let len = data.len();
        let mut j = ((self.count[0] >> 3) & 63) as usize;
        let len_bits = (len as u32) << 3;
        let prev = self.count[0];
        self.count[0] = prev.wrapping_add(len_bits);
        if self.count[0] < len_bits {
            self.count[1] = self.count[1].wrapping_add(1);
        }
        self.count[1] = self.count[1].wrapping_add((len as u64 >> 29) as u32);

        let mut i = 0;
        if j + len > 63 {
            let take = 64 - j;
            self.buffer[j..64].copy_from_slice(&data[..take]);
            transform(&mut self.state, &self.buffer);
            i = take;
            while i + 63 < len {
                let mut block = [0u8; 64];
                block.copy_from_slice(&data[i..i + 64]);
                transform(&mut self.state, &block);
                i += 64;
            }
            j = 0;
        }
        self.buffer[j..j + (len - i)].copy_from_slice(&data[i..len]);
    }

    pub fn finalize(mut self) -> [u8; SHA1_DIGEST_SIZE] {
        let mut finalcount = [0u8; 8];
        for (i, byte) in finalcount.iter_mut().enumerate() {
            let word = if i >= 4 { self.count[0] } else { self.count[1] };
            *byte = ((word >> ((3 - (i & 3)) * 8)) & 0xff) as u8;
        }
        self.update(&[0x80]);
        while (self.count[0] & 504) != 448 {
            self.update(&[0]);
        }
        self.update(&finalcount);
        let mut digest = [0u8; SHA1_DIGEST_SIZE];
        for (i, byte) in digest.iter_mut().enumerate() {
            *byte = ((self.state[i >> 2] >> ((3 - (i & 3)) * 8)) & 0xff) as u8;
        }
        digest
    }

    pub fn digest(data: &[u8]) -> [u8; SHA1_DIGEST_SIZE] {
        let mut h = Self::new();
        h.update(data);
        h.finalize()
    }
}

#[inline]
fn transform(state: &mut [u32; 5], buf: &[u8; 64]) {
    let mut w = [0u32; 16];
    for (i, slot) in w.iter_mut().enumerate() {
        *slot = u32::from_be_bytes([buf[i * 4], buf[i * 4 + 1], buf[i * 4 + 2], buf[i * 4 + 3]]);
    }

    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];

    for i in 0..80 {
        let val = if i < 16 {
            w[i]
        } else {
            let idx = i & 15;
            let v = (w[(i + 13) & 15] ^ w[(i + 8) & 15] ^ w[(i + 2) & 15] ^ w[idx]).rotate_left(1);
            w[idx] = v;
            v
        };
        let (f, k) = match i {
            0..=19 => ((b & (c ^ d)) ^ d, 0x5a827999u32),
            20..=39 => (b ^ c ^ d, 0x6ed9eba1u32),
            40..=59 => (((b | c) & d) | (b & c), 0x8f1bbcdcu32),
            _ => (b ^ c ^ d, 0xca62c1d6u32),
        };
        let temp = a
            .rotate_left(5)
            .wrapping_add(f)
            .wrapping_add(e)
            .wrapping_add(k)
            .wrapping_add(val);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = temp;
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn test_fips_180_vectors() {
        assert_eq!(
            hex(&Sha1::digest(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&Sha1::digest(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
        let mut h = Sha1::new();
        let chunk = [b'a'; 1000];
        for _ in 0..1000 {
            h.update(&chunk);
        }
        assert_eq!(
            hex(&h.finalize()),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }
}
