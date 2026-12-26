#if defined(__linux__) && !defined(_GNU_SOURCE)
#  define _GNU_SOURCE
#endif

#include "rdsh_native.h"

#include <string.h>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#else
#  include <errno.h>
#  include <sys/resource.h>
#  include <unistd.h>
#  if defined(__linux__)
#    include <sys/prctl.h>
#    include <sys/syscall.h>
#    ifndef CLOSE_RANGE_CLOEXEC
#      define CLOSE_RANGE_CLOEXEC (1U << 2)
#    endif
#  endif
#endif

int rdsh_ct_eq_c(const uint8_t *a, const uint8_t *b, size_t n) {
    volatile uint8_t diff = 0;
    size_t i;
    if (n == 0) {
        return 1;
    }
    if (a == NULL || b == NULL) {
        return 0;
    }
    for (i = 0; i < n; ++i) {
        diff = (uint8_t)(diff | (uint8_t)(a[i] ^ b[i]));
    }
    return diff == 0 ? 1 : 0;
}

void rdsh_secure_zero_c(void *ptr, size_t n) {
    if (ptr == NULL || n == 0) {
        return;
    }
#if defined(_WIN32)
    SecureZeroMemory(ptr, n);
#else
    volatile uint8_t *p = (volatile uint8_t *)ptr;
    size_t i;
    for (i = 0; i < n; ++i) {
        p[i] = 0;
    }
#  if defined(__GNUC__) || defined(__clang__)
    __asm__ __volatile__("" : : "r"(ptr) : "memory");
#  endif
#endif
}

size_t rdsh_scan_control_c(const uint8_t *ptr, size_t n) {
    size_t i = 0;
    if (ptr == NULL || n == 0) {
        return 0;
    }
    while (i < n) {
        uint8_t b = ptr[i];
        if (b < 0x20 || b == 0x7F || b == 0xC2 || b == 0xE2) {
            return i;
        }
        ++i;
    }
    return n;
}

size_t rdsh_scan_ascii_run_c(const uint8_t *ptr, size_t n) {
    size_t i = 0;
    if (ptr == NULL || n == 0) {
        return 0;
    }
    while (i + sizeof(uint64_t) <= n) {
        uint64_t word;
        memcpy(&word, ptr + i, sizeof(word));
        if ((word & UINT64_C(0x8080808080808080)) != 0) {
            break;
        }
        i += sizeof(uint64_t);
    }
    while (i < n) {
        if ((ptr[i] & 0x80u) != 0) {
            return i;
        }
        ++i;
    }
    return n;
}

size_t rdsh_count_utf8_leads_c(const uint8_t *ptr, size_t n) {
    size_t count = 0;
    size_t i = 0;
    if (ptr == NULL || n == 0) {
        return 0;
    }
    while (i + sizeof(uint64_t) <= n) {
        uint64_t word;
        uint64_t cont;
        memcpy(&word, ptr + i, sizeof(word));
        /* Continuation bytes match 10xxxxxx: bit 7 set and bit 6 clear. */
        cont = (word & ~((word << 1) & UINT64_C(0x8080808080808080)))
               & UINT64_C(0x8080808080808080);
        if (cont == 0) {
            count += 8;
        } else {
            size_t j;
            for (j = 0; j < 8; ++j) {
                if ((ptr[i + j] & 0xC0u) != 0x80u) {
                    ++count;
                }
            }
        }
        i += sizeof(uint64_t);
    }
    while (i < n) {
        if ((ptr[i] & 0xC0u) != 0x80u) {
            ++count;
        }
        ++i;
    }
    return count;
}

static size_t ceil_div4(size_t run) {
    return (run >> 2) + ((run & 3u) != 0 ? 1u : 0u);
}

size_t rdsh_estimate_tokens_c(const uint8_t *ptr, size_t n) {
    size_t tokens = 0;
    size_t i = 0;
    if (ptr == NULL || n == 0) {
        return 0;
    }
    while (i < n) {
        size_t run = rdsh_scan_ascii_run_c(ptr + i, n - i);
        if (run > 0) {
            tokens += ceil_div4(run);
            i += run;
            if (i >= n) {
                break;
            }
        }
        while (i < n && (ptr[i] & 0x80u) != 0) {
            if ((ptr[i] & 0xC0u) != 0x80u) {
                ++tokens;
            }
            ++i;
        }
    }
    return tokens;
}

int rdsh_next_line_c(
    const uint8_t *ptr,
    size_t n,
    size_t *out_line_end,
    size_t *out_next_pos,
    size_t *out_tokens
) {
    size_t i = 0;
    size_t ascii_run = 0;
    size_t tokens = 0;
    if (ptr == NULL || n == 0 || out_line_end == NULL
        || out_next_pos == NULL || out_tokens == NULL) {
        return 0;
    }
    while (i < n) {
        uint8_t c = ptr[i];
        if (c == '\n') {
            size_t end = i;
            if (end > 0 && ptr[end - 1] == '\r') {
                end -= 1;
            }
            tokens += ceil_div4(ascii_run);
            *out_line_end = end;
            *out_next_pos = i + 1;
            *out_tokens = tokens;
            return 1;
        }
        if (c < 0x80u) {
            /* Skip '\r' only when paired with '\n'; a lone '\r' stays in the line. */
            if (c == '\r' && i + 1 < n && ptr[i + 1] == '\n') {
                ++i;
                continue;
            }
            ++ascii_run;
            if (ascii_run == 4) {
                ++tokens;
                ascii_run = 0;
            }
        } else if ((c & 0xC0u) != 0x80u) {
            if (ascii_run > 0) {
                tokens += ceil_div4(ascii_run);
                ascii_run = 0;
            }
            ++tokens;
        }
        ++i;
    }
    tokens += ceil_div4(ascii_run);
    *out_line_end = n;
    *out_next_pos = n;
    *out_tokens = tokens;
    return 1;
}

int rdsh_harden_process_c(void) {
#if defined(_WIN32)
    return 0;
#else
    int rc = 0;
    struct rlimit rl;
    rl.rlim_cur = 0;
    rl.rlim_max = 0;
    if (setrlimit(RLIMIT_CORE, &rl) != 0) {
        rc = -1;
    }
#  if defined(__linux__) && defined(PR_SET_DUMPABLE)
    if (prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) != 0) {
        rc = -1;
    }
#  endif
    return rc;
#endif
}

int rdsh_cloexec_from_c(unsigned int first_fd) {
#if defined(__linux__) && defined(SYS_close_range)
    long res = syscall(SYS_close_range, first_fd, ~0U, CLOSE_RANGE_CLOEXEC);
    if (res == 0) {
        return 0;
    }
    /* Older kernels lack close_range or CLOSE_RANGE_CLOEXEC; fail open safely. */
    if (errno == ENOSYS || errno == EINVAL || errno == EPERM) {
        return 0;
    }
    return -1;
#else
    (void)first_fd;
    return 0;
#endif
}
