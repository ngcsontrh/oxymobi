//! Cryptographically secure random bytes generation ported from libmobi `randombytes.c`.

use crate::error::{MobiError, Result};

/// Fill `buf` with cryptographically secure random bytes from the OS.
#[cfg(unix)]
pub fn random_bytes(buf: &mut [u8]) -> Result<()> {
    use std::fs::File;
    use std::io::Read;

    if buf.is_empty() {
        return Ok(());
    }
    let mut f = File::open("/dev/urandom").map_err(|_| MobiError::DrmRandomErr)?;
    f.read_exact(buf).map_err(|_| MobiError::DrmRandomErr)
}

/// Fill `buf` with cryptographically secure random bytes from Windows CNG (`bcrypt.dll`).
#[cfg(windows)]
pub fn random_bytes(buf: &mut [u8]) -> Result<()> {
    use std::ffi::c_void;
    use std::ptr;

    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(
            h_algorithm: *mut c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }

    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

    for chunk in buf.chunks_mut(u32::MAX as usize) {
        let status = unsafe {
            BCryptGenRandom(
                ptr::null_mut(),
                chunk.as_mut_ptr(),
                chunk.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            return Err(MobiError::DrmRandomErr);
        }
    }
    Ok(())
}

/// Fallback for unsupported targets.
#[cfg(not(any(unix, windows)))]
pub fn random_bytes(buf: &mut [u8]) -> Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    Err(MobiError::DrmRandomErr)
}
