/*
 * AAPCS64 / Mach-O AArch64 NEON native kernels for rdsh.
 * Self-contained, PIC-safe, zero libc calls, baseline ARMv8-A NEON only.
 */

#ifdef __APPLE__
#  define SYM(name) _##name
#else
#  define SYM(name) name
#endif

.text

/* --------------------------------------------------------------------------
 * int rdsh_ct_eq_asm(const uint8_t *a, const uint8_t *b, size_t n)
 *   x0 = a, x1 = b, x2 = n
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_ct_eq_asm)
.p2align 4
SYM(rdsh_ct_eq_asm):
    mov     x3, #0
    cbz     x2, .Lct_eq_done
    cbz     x0, .Lct_eq_null
    cbz     x1, .Lct_eq_null
    cmp     x2, #8
    b.lo    .Lct_eq_tail
.Lct_eq_loop8:
    ldr     x4, [x0], #8
    ldr     x5, [x1], #8
    eor     x4, x4, x5
    orr     x3, x3, x4
    sub     x2, x2, #8
    cmp     x2, #8
    b.hs    .Lct_eq_loop8
.Lct_eq_tail:
    cbz     x2, .Lct_eq_done
.Lct_eq_loop1:
    ldrb    w4, [x0], #1
    ldrb    w5, [x1], #1
    eor     w4, w4, w5
    orr     x3, x3, x4
    subs    x2, x2, #1
    b.ne    .Lct_eq_loop1
.Lct_eq_done:
    cmp     x3, #0
    cset    w0, eq
    ret
.Lct_eq_null:
    mov     w0, #0
    ret

/* --------------------------------------------------------------------------
 * void rdsh_secure_zero_asm(void *ptr, size_t n)
 *   x0 = ptr, x1 = n
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_secure_zero_asm)
.p2align 4
SYM(rdsh_secure_zero_asm):
    cbz     x0, .Lsz_done
    cbz     x1, .Lsz_done
    cmp     x1, #8
    b.lo    .Lsz_tail
.Lsz_loop8:
    str     xzr, [x0], #8
    sub     x1, x1, #8
    cmp     x1, #8
    b.hs    .Lsz_loop8
.Lsz_tail:
    cbz     x1, .Lsz_done
.Lsz_loop1:
    strb    wzr, [x0], #1
    subs    x1, x1, #1
    b.ne    .Lsz_loop1
.Lsz_done:
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_scan_ascii_run_asm(const uint8_t *ptr, size_t n)
 *   x0 = ptr, x1 = n
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_scan_ascii_run_asm)
.p2align 4
SYM(rdsh_scan_ascii_run_asm):
    mov     x2, #0
    cbz     x0, .Lasc_done
    cbz     x1, .Lasc_done
    and     x3, x1, #-16
    cmp     x3, #16
    b.lo    .Lasc_tail
.Lasc_loop16:
    add     x4, x0, x2
    ld1     {v0.16b}, [x4]
    umaxv   b1, v0.16b
    umov    w5, v1.b[0]
    tbnz    w5, #7, .Lasc_tail
    add     x2, x2, #16
    cmp     x2, x3
    b.lo    .Lasc_loop16
.Lasc_tail:
    cmp     x2, x1
    b.hs    .Lasc_done
.Lasc_loop1:
    ldrb    w5, [x0, x2]
    tbnz    w5, #7, .Lasc_done
    add     x2, x2, #1
    cmp     x2, x1
    b.lo    .Lasc_loop1
.Lasc_done:
    mov     x0, x2
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_scan_control_asm(const uint8_t *ptr, size_t n)
 *   x0 = ptr, x1 = n
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_scan_control_asm)
.p2align 4
SYM(rdsh_scan_control_asm):
    mov     x2, #0
    cbz     x0, .Lctl_done
    cbz     x1, .Lctl_done
    and     x3, x1, #-16
    cmp     x3, #16
    b.lo    .Lctl_tail
    movi    v4.16b, #0x20
    movi    v5.16b, #0x7F
    movi    v6.16b, #0xC2
    movi    v7.16b, #0xE2
.Lctl_loop16:
    add     x4, x0, x2
    ld1     {v0.16b}, [x4]
    cmhi    v1.16b, v4.16b, v0.16b   /* 0x20 > b (unsigned) */
    cmeq    v2.16b, v0.16b, v5.16b   /* b == 0x7F */
    orr     v1.16b, v1.16b, v2.16b
    cmeq    v2.16b, v0.16b, v6.16b   /* b == 0xC2 */
    orr     v1.16b, v1.16b, v2.16b
    cmeq    v2.16b, v0.16b, v7.16b   /* b == 0xE2 */
    orr     v1.16b, v1.16b, v2.16b
    umaxv   b3, v1.16b
    umov    w5, v3.b[0]
    cbnz    w5, .Lctl_tail
    add     x2, x2, #16
    cmp     x2, x3
    b.lo    .Lctl_loop16
.Lctl_tail:
    cmp     x2, x1
    b.hs    .Lctl_done
.Lctl_loop1:
    ldrb    w5, [x0, x2]
    cmp     w5, #0x20
    b.lo    .Lctl_done
    cmp     w5, #0x7F
    b.eq    .Lctl_done
    cmp     w5, #0xC2
    b.eq    .Lctl_done
    cmp     w5, #0xE2
    b.eq    .Lctl_done
    add     x2, x2, #1
    cmp     x2, x1
    b.lo    .Lctl_loop1
.Lctl_done:
    mov     x0, x2
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_count_utf8_leads_asm(const uint8_t *ptr, size_t n)
 *   x0 = ptr, x1 = n
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_count_utf8_leads_asm)
.p2align 4
SYM(rdsh_count_utf8_leads_asm):
    mov     x2, #0              /* x2 = offset */
    mov     x6, #0              /* x6 = total count */
    cbz     x0, .Lutf_done
    cbz     x1, .Lutf_done
    and     x3, x1, #-16
    cmp     x3, #16
    b.lo    .Lutf_tail
    movi    v1.16b, #0xBF       /* -65 signed */
    movi    v2.16b, #0          /* per-lane byte accumulator */
    mov     w7, #0              /* batch counter (flush every 255) */
.Lutf_loop16:
    add     x4, x0, x2
    ld1     {v0.16b}, [x4]
    cmgt    v0.16b, v0.16b, v1.16b   /* 0xFF (-1) for lead byte */
    sub     v2.16b, v2.16b, v0.16b   /* acc += 1 per matching lane */
    add     x2, x2, #16
    add     w7, w7, #1
    cmp     w7, #255
    b.lo    .Lutf_check
    uaddlv  h3, v2.16b
    umov    w5, v3.h[0]
    add     x6, x6, x5
    movi    v2.16b, #0
    mov     w7, #0
.Lutf_check:
    cmp     x2, x3
    b.lo    .Lutf_loop16
    /* Flush remaining lanes in v2. */
    uaddlv  h3, v2.16b
    umov    w5, v3.h[0]
    add     x6, x6, x5
.Lutf_tail:
    cmp     x2, x1
    b.hs    .Lutf_done
.Lutf_loop1:
    ldrb    w5, [x0, x2]
    and     w5, w5, #0xC0
    cmp     w5, #0x80
    cset    w5, ne
    add     x6, x6, x5
    add     x2, x2, #1
    cmp     x2, x1
    b.lo    .Lutf_loop1
.Lutf_done:
    mov     x0, x6
    ret

#if defined(__linux__) && defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
