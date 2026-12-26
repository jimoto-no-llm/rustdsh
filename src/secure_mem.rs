//! Constant-time secret comparisons and non-elidable memory zeroization.
//!
//! Dispatches to native assembly (Unix x86_64/AArch64) or C11 (Windows/other)
//! when `native-c-asm` is enabled, with a volatile + compiler-fence Rust fallback.

#[cfg(all(rdsh_has_c, any(test, not(rdsh_has_asm))))]
#[link(name = "rdsh_native", kind = "static")]
extern "C" {
    fn rdsh_ct_eq_c(a: *const u8, b: *const u8, n: usize) -> std::ffi::c_int;
    #[cfg(not(rdsh_has_asm))]
    fn rdsh_secure_zero_c(ptr: *mut std::ffi::c_void, n: usize);
}

#[cfg(rdsh_has_asm)]
#[link(name = "rdsh_native", kind = "static")]
extern "C" {
    fn rdsh_ct_eq_asm(a: *const u8, b: *const u8, n: usize) -> std::ffi::c_int;
    fn rdsh_secure_zero_asm(ptr: *mut std::ffi::c_void, n: usize);
}

/// Compares `a` and `b` in constant time when lengths match (lengths are public).
#[inline(never)]
pub(crate) fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    if a.is_empty() {
        return true;
    }
    #[cfg(rdsh_has_asm)]
    {
        // SAFETY: both slices have length `a.len()` and are valid for reads.
        unsafe { rdsh_ct_eq_asm(a.as_ptr(), b.as_ptr(), a.len()) != 0 }
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: both slices have length `a.len()` and are valid for reads.
        unsafe { rdsh_ct_eq_c(a.as_ptr(), b.as_ptr(), a.len()) != 0 }
    }
    #[cfg(not(rdsh_has_c))]
    {
        ct_eq_rust(a, b)
    }
}

/// Zeroes every byte of `buf` in a way the compiler cannot optimize away.
#[inline(never)]
pub(crate) fn secure_zero(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    #[cfg(rdsh_has_asm)]
    {
        // SAFETY: `buf` is uniquely borrowed and valid for `buf.len()` byte writes.
        unsafe { rdsh_secure_zero_asm(buf.as_mut_ptr().cast(), buf.len()) };
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: `buf` is uniquely borrowed and valid for `buf.len()` byte writes.
        unsafe { rdsh_secure_zero_c(buf.as_mut_ptr().cast(), buf.len()) };
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
    #[cfg(not(rdsh_has_c))]
    {
        secure_zero_rust(buf);
    }
}

/// Zeroes the backing byte buffer of a `String` before clearing it.
pub(crate) fn zero_string(s: &mut String) {
    // SAFETY: zero bytes (`0x00`) are valid UTF-8, and `clear()` resets len to 0.
    unsafe {
        let bytes = s.as_bytes_mut();
        secure_zero(bytes);
    }
    s.clear();
}

#[cfg(any(test, not(rdsh_has_c)))]
fn ct_eq_rust(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}

#[cfg(any(test, not(rdsh_has_c)))]
fn secure_zero_rust(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        // SAFETY: `b` points to an initialized, uniquely borrowed byte.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ct_eq_matches_rust_across_sizes_and_single_bit_flips() {
        assert!(ct_eq(b"", b""));
        assert!(!ct_eq(b"a", b"ab"));
        for len in [1, 7, 8, 9, 15, 16, 17, 32, 64, 65] {
            let a: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let mut b = a.clone();
            assert!(ct_eq(&a, &b));
            assert!(ct_eq_rust(&a, &b));
            #[cfg(rdsh_has_c)]
            assert_eq!(unsafe { rdsh_ct_eq_c(a.as_ptr(), b.as_ptr(), a.len()) }, 1);
            for pos in [0, len / 2, len - 1] {
                b[pos] ^= 0x01;
                assert!(!ct_eq(&a, &b), "len={len} pos={pos}");
                assert!(!ct_eq_rust(&a, &b));
                #[cfg(rdsh_has_c)]
                assert_eq!(unsafe { rdsh_ct_eq_c(a.as_ptr(), b.as_ptr(), a.len()) }, 0);
                b[pos] ^= 0x01;
            }
        }
    }

    #[test]
    fn secure_zero_wipes_buffers_and_strings() {
        for len in [0, 1, 7, 8, 16, 33, 128] {
            let mut buf = vec![0xA5u8; len];
            secure_zero(&mut buf);
            assert!(buf.iter().all(|&b| b == 0));

            let mut buf2 = vec![0x5Au8; len];
            secure_zero_rust(&mut buf2);
            assert!(buf2.iter().all(|&b| b == 0));
        }
        let mut secret = String::from("sk-secret-token-value");
        let ptr = secret.as_ptr();
        let old_len = secret.len();
        zero_string(&mut secret);
        assert!(secret.is_empty());
        // Capacity still owns the allocation; verify wiped bytes in place.
        assert!(secret.capacity() >= old_len);
        let wiped = unsafe { std::slice::from_raw_parts(ptr, old_len) };
        assert!(wiped.iter().all(|&b| b == 0));
    }
}
