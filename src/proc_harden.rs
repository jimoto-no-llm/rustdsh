//! Process-level hardening primitives (core dump suppression and FD cloexec).

#[cfg(rdsh_has_c)]
#[link(name = "rdsh_native", kind = "static")]
extern "C" {
    fn rdsh_harden_process_c() -> std::ffi::c_int;
    #[cfg(unix)]
    fn rdsh_cloexec_from_c(first_fd: std::ffi::c_uint) -> std::ffi::c_int;
}

/// Disables core dumps and dumpable ptrace attachment for secret-handling servers.
pub(crate) fn harden_secret_process() {
    #[cfg(rdsh_has_c)]
    {
        // Best-effort: restricted containers may disallow prctl/setrlimit.
        // SAFETY: no pointers passed; invokes standard POSIX/Linux process controls.
        let _ = unsafe { rdsh_harden_process_c() };
    }
    #[cfg(all(unix, not(rdsh_has_c)))]
    {
        let rl = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `rl` is a valid initialized `libc::rlimit`.
        let _ = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &rl) };
        #[cfg(target_os = "linux")]
        {
            // SAFETY: PR_SET_DUMPABLE with 0 disables core dumps and non-root ptrace.
            let _ = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) };
        }
    }
}

/// Marks file descriptors >= `first_fd` close-on-exec using an async-signal-safe path.
///
/// Safe to invoke inside `CommandExt::pre_exec` because it never allocates and
/// uses `CLOSE_RANGE_CLOEXEC` (preserving Rust's exec-error pipe until `execve`).
#[cfg(unix)]
pub(crate) unsafe fn mark_cloexec_from_async_signal_safe(first_fd: u32) {
    #[cfg(rdsh_has_c)]
    {
        let _ = rdsh_cloexec_from_c(first_fd);
    }
    #[cfg(all(target_os = "linux", not(rdsh_has_c)))]
    {
        // CLOSE_RANGE_CLOEXEC = 1 << 2; ignore ENOSYS/EINVAL on older kernels.
        let _ = libc::syscall(libc::SYS_close_range, first_fd, u32::MAX, 4u32);
    }
    #[cfg(all(not(target_os = "linux"), not(rdsh_has_c)))]
    {
        let _ = first_fd;
    }
}

/// Configures a detached Unix child inside `pre_exec` (new session, ignore SIGHUP, cloexec FDs).
#[cfg(unix)]
pub(crate) fn apply_detached_pre_exec(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: closure invokes only async-signal-safe libc/syscall primitives.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            mark_cloexec_from_async_signal_safe(3);
            Ok(())
        });
    }
}
