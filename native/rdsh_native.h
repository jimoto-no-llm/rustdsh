#ifndef RDSH_NATIVE_H
#define RDSH_NATIVE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Returns 1 when `a[..n]` and `b[..n]` are byte-identical in constant time. */
int rdsh_ct_eq_c(const uint8_t *a, const uint8_t *b, size_t n);

/* Zeroes `n` bytes at `ptr` using a barrier the optimizer cannot elide. */
void rdsh_secure_zero_c(void *ptr, size_t n);

/* Returns offset of first control candidate (<0x20, 0x7F, 0xC2, 0xE2), or `n`. */
size_t rdsh_scan_control_c(const uint8_t *ptr, size_t n);

/* Returns offset of first non-ASCII byte (>=0x80), or `n`. */
size_t rdsh_scan_ascii_run_c(const uint8_t *ptr, size_t n);

/* Counts UTF-8 lead bytes ((b & 0xC0) != 0x80) in `ptr[..n]`. */
size_t rdsh_count_utf8_leads_c(const uint8_t *ptr, size_t n);

/* Estimates tokens: ceil(ascii_run / 4) plus 1 per non-ASCII lead byte. */
size_t rdsh_estimate_tokens_c(const uint8_t *ptr, size_t n);

/*
 * Scans one line with Rust `str::lines()` semantics while estimating its tokens.
 * Writes line end (excluding CRLF/LF), next cursor, and line tokens.
 * Returns 1 when a line was produced, 0 when `n == 0`.
 */
int rdsh_next_line_c(
    const uint8_t *ptr,
    size_t n,
    size_t *out_line_end,
    size_t *out_next_pos,
    size_t *out_tokens
);

/* Disables core dumps and dumpable state for secret-handling processes. */
int rdsh_harden_process_c(void);

/*
 * Marks open file descriptors >= `first_fd` close-on-exec using an
 * async-signal-safe syscall where supported (tolerates ENOSYS/EINVAL).
 */
int rdsh_cloexec_from_c(unsigned int first_fd);

#ifdef __cplusplus
}
#endif

#endif /* RDSH_NATIVE_H */
