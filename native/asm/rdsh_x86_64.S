/*
 * System V AMD64 / Mach-O x86_64 SSE2 native kernels for rdsh.
 * Self-contained, PIC-safe, zero libc calls, baseline SSE2 only.
 */

#ifdef __APPLE__
#  define SYM(name) _##name
#else
#  define SYM(name) name
#endif

.text

/* --------------------------------------------------------------------------
 * int rdsh_ct_eq_asm(const uint8_t *a, const uint8_t *b, size_t n)
 *   rdi = a, rsi = b, rdx = n
 * Returns 1 if equal, 0 otherwise, with zero secret-dependent branches.
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_ct_eq_asm)
.p2align 4
SYM(rdsh_ct_eq_asm):
    xorl    %ecx, %ecx          /* rcx = accumulated XOR diff */
    testq   %rdx, %rdx
    jz      .Lct_eq_done
    testq   %rdi, %rdi
    jz      .Lct_eq_null
    testq   %rsi, %rsi
    jz      .Lct_eq_null
    cmpq    $8, %rdx
    jb      .Lct_eq_tail
.Lct_eq_loop8:
    movq    (%rdi), %r8
    xorq    (%rsi), %r8
    orq     %r8, %rcx
    addq    $8, %rdi
    addq    $8, %rsi
    subq    $8, %rdx
    cmpq    $8, %rdx
    jae     .Lct_eq_loop8
.Lct_eq_tail:
    testq   %rdx, %rdx
    jz      .Lct_eq_done
.Lct_eq_loop1:
    movzbl  (%rdi), %r8d
    movzbl  (%rsi), %r9d
    xorl    %r9d, %r8d
    orq     %r8, %rcx
    incq    %rdi
    incq    %rsi
    decq    %rdx
    jnz     .Lct_eq_loop1
.Lct_eq_done:
    testq   %rcx, %rcx
    sete    %al
    movzbl  %al, %eax
    ret
.Lct_eq_null:
    xorl    %eax, %eax
    ret

/* --------------------------------------------------------------------------
 * void rdsh_secure_zero_asm(void *ptr, size_t n)
 *   rdi = ptr, rsi = n
 * Non-elidable zeroization of secret memory.
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_secure_zero_asm)
.p2align 4
SYM(rdsh_secure_zero_asm):
    testq   %rdi, %rdi
    jz      .Lsz_done
    testq   %rsi, %rsi
    jz      .Lsz_done
    xorl    %eax, %eax
    movq    %rsi, %rcx
    rep stosb
.Lsz_done:
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_scan_ascii_run_asm(const uint8_t *ptr, size_t n)
 *   rdi = ptr, rsi = n
 * Returns offset of first non-ASCII byte (>= 0x80), or n.
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_scan_ascii_run_asm)
.p2align 4
SYM(rdsh_scan_ascii_run_asm):
    xorl    %ecx, %ecx          /* rcx = current offset */
    testq   %rdi, %rdi
    jz      .Lasc_done
    testq   %rsi, %rsi
    jz      .Lasc_done
    movq    %rsi, %rdx
    andq    $-16, %rdx          /* rdx = floor(n / 16) * 16 */
    cmpq    $16, %rdx
    jb      .Lasc_tail
.Lasc_loop16:
    movdqu  (%rdi,%rcx), %xmm0
    pmovmskb %xmm0, %eax
    testl   %eax, %eax
    jnz     .Lasc_found16
    addq    $16, %rcx
    cmpq    %rdx, %rcx
    jb      .Lasc_loop16
.Lasc_tail:
    cmpq    %rsi, %rcx
    jae     .Lasc_done
.Lasc_loop1:
    movzbl  (%rdi,%rcx), %eax
    testl   $0x80, %eax
    jnz     .Lasc_done
    incq    %rcx
    cmpq    %rsi, %rcx
    jb      .Lasc_loop1
.Lasc_done:
    movq    %rcx, %rax
    ret
.Lasc_found16:
    bsfl    %eax, %eax
    addq    %rcx, %rax
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_scan_control_asm(const uint8_t *ptr, size_t n)
 *   rdi = ptr, rsi = n
 * Returns offset of first byte in {< 0x20, 0x7F, 0xC2, 0xE2}, or n.
 * Uses SSE2 biased signed comparison: (b ^ 0x80) < (0x20 ^ 0x80 = 0xA0).
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_scan_control_asm)
.p2align 4
SYM(rdsh_scan_control_asm):
    xorl    %ecx, %ecx
    testq   %rdi, %rdi
    jz      .Lctl_done
    testq   %rsi, %rsi
    jz      .Lctl_done
    movq    %rsi, %rdx
    andq    $-16, %rdx
    cmpq    $16, %rdx
    jb      .Lctl_tail

    /* Broadcast constant byte vectors using baseline SSE2. */
    movl    $0x80808080, %eax
    movd    %eax, %xmm4
    pshufd  $0, %xmm4, %xmm4    /* xmm4 = 0x80 * 16 */

    movl    $0xA0A0A0A0, %eax
    movd    %eax, %xmm5
    pshufd  $0, %xmm5, %xmm5    /* xmm5 = 0xA0 * 16 (biased 0x20) */

    movl    $0x7F7F7F7F, %eax
    movd    %eax, %xmm6
    pshufd  $0, %xmm6, %xmm6    /* xmm6 = 0x7F * 16 */

    movl    $0xC2C2C2C2, %eax
    movd    %eax, %xmm7
    pshufd  $0, %xmm7, %xmm7    /* xmm7 = 0xC2 * 16 */

    movl    $0xE2E2E2E2, %eax
    movd    %eax, %xmm8
    pshufd  $0, %xmm8, %xmm8    /* xmm8 = 0xE2 * 16 */

.Lctl_loop16:
    movdqu  (%rdi,%rcx), %xmm0
    movdqa  %xmm0, %xmm1
    pxor    %xmm4, %xmm1        /* biased = b ^ 0x80 */
    movdqa  %xmm5, %xmm2
    pcmpgtb %xmm1, %xmm2        /* 0xA0 > biased  <=>  unsigned(b) < 0x20 */

    movdqa  %xmm0, %xmm1
    pcmpeqb %xmm6, %xmm1        /* b == 0x7F */
    por     %xmm1, %xmm2

    movdqa  %xmm0, %xmm1
    pcmpeqb %xmm7, %xmm1        /* b == 0xC2 */
    por     %xmm1, %xmm2

    pcmpeqb %xmm8, %xmm0        /* b == 0xE2 */
    por     %xmm0, %xmm2

    pmovmskb %xmm2, %eax
    testl   %eax, %eax
    jnz     .Lctl_found16
    addq    $16, %rcx
    cmpq    %rdx, %rcx
    jb      .Lctl_loop16

.Lctl_tail:
    cmpq    %rsi, %rcx
    jae     .Lctl_done
.Lctl_loop1:
    movzbl  (%rdi,%rcx), %eax
    cmpl    $0x20, %eax
    jb      .Lctl_done
    cmpl    $0x7F, %eax
    je      .Lctl_done
    cmpl    $0xC2, %eax
    je      .Lctl_done
    cmpl    $0xE2, %eax
    je      .Lctl_done
    incq    %rcx
    cmpq    %rsi, %rcx
    jb      .Lctl_loop1
.Lctl_done:
    movq    %rcx, %rax
    ret
.Lctl_found16:
    bsfl    %eax, %eax
    addq    %rcx, %rax
    ret

/* --------------------------------------------------------------------------
 * size_t rdsh_count_utf8_leads_asm(const uint8_t *ptr, size_t n)
 *   rdi = ptr, rsi = n
 * Counts bytes where (b & 0xC0) != 0x80, equivalent to (int8_t)b > -65 (0xBF).
 * Uses baseline SSE2 + portable 16-bit SWAR popcount (no POPCNT ISA needed).
 * -------------------------------------------------------------------------- */
.globl SYM(rdsh_count_utf8_leads_asm)
.p2align 4
SYM(rdsh_count_utf8_leads_asm):
    xorl    %r8d, %r8d          /* r8 = lead count */
    testq   %rdi, %rdi
    jz      .Lutf_done
    testq   %rsi, %rsi
    jz      .Lutf_done
    xorl    %ecx, %ecx          /* rcx = offset */
    movq    %rsi, %rdx
    andq    $-16, %rdx
    cmpq    $16, %rdx
    jb      .Lutf_tail

    movl    $0xBFBFBFBF, %eax
    movd    %eax, %xmm1
    pshufd  $0, %xmm1, %xmm1    /* xmm1 = -65 (0xBF) * 16 */

.Lutf_loop16:
    movdqu  (%rdi,%rcx), %xmm0
    pcmpgtb %xmm1, %xmm0        /* 0xFF where (int8_t)b > -65 (lead byte) */
    pmovmskb %xmm0, %eax        /* 16-bit bitmask of lead bytes */
    /* Portable 16-bit SWAR popcount of eax. */
    movl    %eax, %r9d
    shrl    $1, %r9d
    andl    $0x5555, %r9d
    subl    %r9d, %eax
    movl    %eax, %r9d
    andl    $0x3333, %eax
    shrl    $2, %r9d
    andl    $0x3333, %r9d
    addl    %r9d, %eax
    movl    %eax, %r9d
    shrl    $4, %r9d
    addl    %r9d, %eax
    andl    $0x0F0F, %eax
    movl    %eax, %r9d
    shrl    $8, %r9d
    addl    %r9d, %eax
    andl    $0x001F, %eax
    addq    %rax, %r8
    addq    $16, %rcx
    cmpq    %rdx, %rcx
    jb      .Lutf_loop16

.Lutf_tail:
    cmpq    %rsi, %rcx
    jae     .Lutf_done
.Lutf_loop1:
    movzbl  (%rdi,%rcx), %eax
    andl    $0xC0, %eax
    cmpl    $0x80, %eax
    setne   %al
    movzbl  %al, %eax
    addq    %rax, %r8
    incq    %rcx
    cmpq    %rsi, %rcx
    jb      .Lutf_loop1
.Lutf_done:
    movq    %r8, %rax
    ret

#if defined(__linux__) && defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
