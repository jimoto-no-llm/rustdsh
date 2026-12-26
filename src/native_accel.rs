//! Native C and assembly acceleration kernels with bit-identical Rust fallbacks.
//!
//! When compiled with the default `native-c-asm` feature, hot text-scanning and
//! token-counting paths dispatch to hand-tuned SSE2/NEON assembly (Unix x86_64
//! and AArch64) or portable C11 (Windows and other architectures). Disabling the
//! feature keeps the exact same behavior in pure Rust.

#[cfg(rdsh_has_c)]
#[link(name = "rdsh_native", kind = "static")]
extern "C" {
    #[cfg(any(test, not(rdsh_has_asm)))]
    fn rdsh_scan_control_c(ptr: *const u8, n: usize) -> usize;
    #[cfg(any(test, not(rdsh_has_asm)))]
    fn rdsh_scan_ascii_run_c(ptr: *const u8, n: usize) -> usize;
    #[cfg(any(test, not(rdsh_has_asm)))]
    fn rdsh_count_utf8_leads_c(ptr: *const u8, n: usize) -> usize;
    #[cfg(any(test, not(rdsh_has_asm)))]
    fn rdsh_estimate_tokens_c(ptr: *const u8, n: usize) -> usize;
    fn rdsh_next_line_c(
        ptr: *const u8,
        n: usize,
        out_line_end: *mut usize,
        out_next_pos: *mut usize,
        out_tokens: *mut usize,
    ) -> std::ffi::c_int;
}

#[cfg(rdsh_has_asm)]
#[link(name = "rdsh_native", kind = "static")]
extern "C" {
    fn rdsh_scan_control_asm(ptr: *const u8, n: usize) -> usize;
    fn rdsh_scan_ascii_run_asm(ptr: *const u8, n: usize) -> usize;
    fn rdsh_count_utf8_leads_asm(ptr: *const u8, n: usize) -> usize;
}

/// Returns the byte offset of the first control-character candidate
/// (`< 0x20`, `0x7F`, `0xC2`, or `0xE2`), or `bytes.len()` when clean.
#[inline]
pub(crate) fn scan_control(bytes: &[u8]) -> usize {
    #[cfg(rdsh_has_asm)]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_scan_control_asm(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_scan_control_c(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(not(rdsh_has_c))]
    {
        scan_control_rust(bytes)
    }
}

/// Returns the byte offset of the first non-ASCII byte (`>= 0x80`), or `bytes.len()`.
#[inline]
pub(crate) fn scan_ascii_run(bytes: &[u8]) -> usize {
    #[cfg(rdsh_has_asm)]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_scan_ascii_run_asm(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_scan_ascii_run_c(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(not(rdsh_has_c))]
    {
        scan_ascii_run_rust(bytes)
    }
}

/// Counts UTF-8 lead bytes (`(b & 0xC0) != 0x80`) in `bytes`.
#[inline]
pub(crate) fn count_utf8_leads(bytes: &[u8]) -> usize {
    #[cfg(rdsh_has_asm)]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_count_utf8_leads_asm(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_count_utf8_leads_c(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(not(rdsh_has_c))]
    {
        count_utf8_leads_rust(bytes)
    }
}

/// Estimates token count using the frozen rule: `ceil(ascii_run / 4)` plus 1 per non-ASCII scalar.
#[inline]
pub(crate) fn estimate_tokens_bytes(bytes: &[u8]) -> usize {
    #[cfg(rdsh_has_asm)]
    {
        let mut tokens = 0usize;
        let mut i = 0usize;
        let n = bytes.len();
        while i < n {
            let run = scan_ascii_run(&bytes[i..]);
            if run > 0 {
                tokens += run.div_ceil(4);
                i += run;
                if i >= n {
                    break;
                }
            }
            while i < n && bytes[i] >= 0x80 {
                if bytes[i] & 0xC0 != 0x80 {
                    tokens += 1;
                }
                i += 1;
            }
        }
        tokens
    }
    #[cfg(all(rdsh_has_c, not(rdsh_has_asm)))]
    {
        // SAFETY: `bytes.as_ptr()` is valid for reads of `bytes.len()` bytes.
        unsafe { rdsh_estimate_tokens_c(bytes.as_ptr(), bytes.len()) }
    }
    #[cfg(not(rdsh_has_c))]
    {
        estimate_tokens_rust(bytes)
    }
}

/// Scans one line matching `str::lines()` and returns `(line_end, next_pos, line_tokens)`.
#[inline]
pub(crate) fn next_line_with_tokens(bytes: &[u8]) -> Option<(usize, usize, usize)> {
    if bytes.is_empty() {
        return None;
    }
    #[cfg(rdsh_has_c)]
    {
        let mut line_end = 0usize;
        let mut next_pos = 0usize;
        let mut tokens = 0usize;
        // SAFETY: `bytes` is valid for `bytes.len()` reads; output pointers are valid and aligned.
        let produced = unsafe {
            rdsh_next_line_c(
                bytes.as_ptr(),
                bytes.len(),
                &mut line_end,
                &mut next_pos,
                &mut tokens,
            )
        };
        if produced != 0 {
            Some((line_end, next_pos, tokens))
        } else {
            None
        }
    }
    #[cfg(not(rdsh_has_c))]
    {
        next_line_with_tokens_rust(bytes)
    }
}

/// Pure-Rust reference implementation of `scan_control`.
#[cfg(any(test, not(rdsh_has_c)))]
pub(crate) fn scan_control_rust(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .position(|&b| b < 0x20 || b == 0x7F || b == 0xC2 || b == 0xE2)
        .unwrap_or(bytes.len())
}

/// Pure-Rust reference implementation of `scan_ascii_run`.
#[cfg(any(test, not(rdsh_has_c)))]
pub(crate) fn scan_ascii_run_rust(bytes: &[u8]) -> usize {
    bytes.iter().position(|&b| b >= 0x80).unwrap_or(bytes.len())
}

/// Pure-Rust reference implementation of `count_utf8_leads`.
#[cfg(any(test, not(rdsh_has_c)))]
pub(crate) fn count_utf8_leads_rust(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b & 0xC0 != 0x80).count()
}

/// Pure-Rust reference implementation of `estimate_tokens_bytes`.
#[cfg(any(test, not(rdsh_has_c)))]
pub(crate) fn estimate_tokens_rust(bytes: &[u8]) -> usize {
    let mut tokens = 0usize;
    let mut ascii_run = 0usize;
    for &c in bytes {
        if c < 0x80 {
            ascii_run += 1;
            if ascii_run == 4 {
                tokens += 1;
                ascii_run = 0;
            }
        } else if c & 0xC0 != 0x80 {
            if ascii_run > 0 {
                tokens += ascii_run.div_ceil(4);
                ascii_run = 0;
            }
            tokens += 1;
        }
    }
    tokens + ascii_run.div_ceil(4)
}

/// Pure-Rust reference implementation of `next_line_with_tokens`.
#[cfg(any(test, not(rdsh_has_c)))]
pub(crate) fn next_line_with_tokens_rust(bytes: &[u8]) -> Option<(usize, usize, usize)> {
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0usize;
    let mut ascii_run = 0usize;
    let mut tokens = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\n' {
            let mut end = i;
            if end > 0 && bytes[end - 1] == b'\r' {
                end -= 1;
            }
            tokens += ascii_run.div_ceil(4);
            return Some((end, i + 1, tokens));
        }
        if c < 0x80 {
            if c == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
                continue;
            }
            ascii_run += 1;
            if ascii_run == 4 {
                tokens += 1;
                ascii_run = 0;
            }
        } else if c & 0xC0 != 0x80 {
            if ascii_run > 0 {
                tokens += ascii_run.div_ceil(4);
                ascii_run = 0;
            }
            tokens += 1;
        }
        i += 1;
    }
    tokens += ascii_run.div_ceil(4);
    Some((bytes.len(), bytes.len(), tokens))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_control_matches_rust_for_all_bytes_and_alignments() {
        assert_eq!(scan_control(b""), 0);
        // Every single byte value 0..=255 at every offset 0..48 (covers SIMD & tail boundaries).
        for byte in 0u8..=255u8 {
            for pos in [0usize, 1, 7, 15, 16, 17, 31, 32, 33, 47] {
                let mut buf = vec![b'A'; pos + 20];
                buf[pos] = byte;
                // Slice from unaligned offsets 0..4 as well.
                for align in 0..4.min(buf.len()) {
                    let slice = &buf[align..];
                    let expected = scan_control_rust(slice);
                    assert_eq!(
                        scan_control(slice),
                        expected,
                        "byte=0x{byte:02x} pos={pos} align={align}"
                    );
                    #[cfg(rdsh_has_c)]
                    {
                        let c_res = unsafe { rdsh_scan_control_c(slice.as_ptr(), slice.len()) };
                        assert_eq!(c_res, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn scan_ascii_run_matches_rust_across_lengths_and_boundaries() {
        assert_eq!(scan_ascii_run(b""), 0);
        for len in 0..=70 {
            let pure = vec![b'z'; len];
            assert_eq!(scan_ascii_run(&pure), len);
            for non_ascii_pos in [0, 1, 7, 8, 15, 16, 17, 31, 32, len.saturating_sub(1)] {
                if non_ascii_pos < len {
                    let mut mixed = pure.clone();
                    mixed[non_ascii_pos] = 0xE3;
                    let expected = scan_ascii_run_rust(&mixed);
                    assert_eq!(scan_ascii_run(&mixed), expected);
                    #[cfg(rdsh_has_c)]
                    {
                        let c_res = unsafe { rdsh_scan_ascii_run_c(mixed.as_ptr(), mixed.len()) };
                        assert_eq!(c_res, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn count_utf8_leads_matches_rust_across_large_and_unaligned_inputs() {
        let samples = [
            "".to_string(),
            "a".to_string(),
            "a".repeat(15),
            "a".repeat(16),
            "a".repeat(17),
            "a".repeat(65),
            "日本語とEnglishと🚀絵文字".repeat(300),
            (0..=255u8).cycle().take(5000).map(|b| b as char).collect(),
        ];
        for s in &samples {
            let b = s.as_bytes();
            let expected = count_utf8_leads_rust(b);
            assert_eq!(count_utf8_leads(b), expected);
            #[cfg(rdsh_has_c)]
            {
                let c_res = unsafe { rdsh_count_utf8_leads_c(b.as_ptr(), b.len()) };
                assert_eq!(c_res, expected);
            }
        }
        // Raw byte stress (including every continuation byte 0x80..=0xBF and lead byte).
        let raw: Vec<u8> = (0u8..=255u8).cycle().take(4200).collect();
        for start in 0..17 {
            let slice = &raw[start..];
            let expected = count_utf8_leads_rust(slice);
            assert_eq!(count_utf8_leads(slice), expected);
            #[cfg(rdsh_has_c)]
            {
                let c_res = unsafe { rdsh_count_utf8_leads_c(slice.as_ptr(), slice.len()) };
                assert_eq!(c_res, expected);
            }
        }
    }

    #[test]
    fn estimate_tokens_and_next_line_match_rust_reference() {
        let cases = [
            "",
            "\n",
            "\r\n",
            "hello\rworld\r\n日本語abc\n最終行",
            "abcd\nefgh\r\n日本語テスト\r単体CR\n",
        ];
        for case in cases {
            let b = case.as_bytes();
            let expected = estimate_tokens_rust(b);
            assert_eq!(estimate_tokens_bytes(b), expected);
            #[cfg(rdsh_has_c)]
            {
                let c_res = unsafe { rdsh_estimate_tokens_c(b.as_ptr(), b.len()) };
                assert_eq!(c_res, expected);
            }
            let mut pos = 0usize;
            while pos < b.len() {
                let actual = next_line_with_tokens(&b[pos..]);
                let reference = next_line_with_tokens_rust(&b[pos..]);
                assert_eq!(actual, reference, "case={case:?} pos={pos}");
                let (_, step, _) = actual.unwrap();
                pos += step;
            }
        }
    }
}
