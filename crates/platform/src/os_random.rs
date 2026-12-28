// SPDX-License-Identifier: GPL-3.0-or-later
//! Random bytes from the operating system, for multiplayer keys and invitations (never for the simulation, whose
//! randomness is the game's own). Windows: `BCryptGenRandom` with the system's preferred generator. Elsewhere:
//! `/dev/urandom`.

/// Fills `buf` with random bytes from the operating system, or says why it could not.
pub fn fill(buf: &mut [u8]) -> Result<(), String> {
    imp::fill(buf)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(alg: *mut c_void, buf: *mut u8, len: u32, flags: u32) -> i32;
    }
    pub fn fill(buf: &mut [u8]) -> Result<(), String> {
        for part in buf.chunks_mut(1 << 20) {
            // SAFETY: `part` is a valid writable buffer of the given length; no algorithm handle is needed with
            // the system-preferred flag.
            let status = unsafe {
                BCryptGenRandom(std::ptr::null_mut(), part.as_mut_ptr(), part.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
            };
            if status != 0 {
                return Err(format!("The system random generator failed ({status:#x})"));
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io::Read;
    pub fn fill(buf: &mut [u8]) -> Result<(), String> {
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(buf))
            .map_err(|e| format!("The system random generator failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fills_differently_each_time() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        super::fill(&mut a).unwrap();
        super::fill(&mut b).unwrap();
        assert_ne!(a, b);
        assert_ne!(a, [0; 32]);
        super::fill(&mut []).unwrap();
    }
}
