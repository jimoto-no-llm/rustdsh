fn main() {
    println!("cargo::rustc-check-cfg=cfg(rdsh_has_c)");
    println!("cargo::rustc-check-cfg=cfg(rdsh_has_asm)");
    println!("cargo:rerun-if-changed=assets/rdsh.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=native/rdsh_native.h");
    println!("cargo:rerun-if-changed=native/rdsh_native.c");
    println!("cargo:rerun-if-changed=native/asm/rdsh_x86_64.S");
    println!("cargo:rerun-if-changed=native/asm/rdsh_aarch64.S");

    if std::env::var_os("CARGO_FEATURE_NATIVE_C_ASM").is_some() {
        build_native_kernels();
    }

    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows") {
        // Reserve an 8 MiB main-thread stack on Windows (matching Linux/macOS)
        // so clap's derived parser frames never overflow the 1 MiB default.
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg-bins=/STACK:8388608"),
            Ok("gnu") => println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608"),
            _ => {}
        }
        embed_resource::compile_for("assets/rdsh.rc", ["rdsh"], embed_resource::NONE)
            .manifest_required()
            .expect("Windows rdsh icon resource compilation failed");
    }
}

fn build_native_kernels() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let mut build = cc::Build::new();
    build.file("native/rdsh_native.c").include("native");
    if target_env == "msvc" {
        build.flag("/O2");
    } else {
        build
            .flag("-std=c11")
            .flag("-O3")
            .flag("-Wall")
            .flag("-Wextra");
    }

    // Assemble hand-tuned GAS kernels on Unix x86_64 and AArch64; Windows MSVC
    // uses the portable C11 implementation to avoid GAS toolchain dependencies.
    let use_asm = target_os != "windows" && target_env != "msvc";
    if use_asm && target_arch == "x86_64" {
        build.file("native/asm/rdsh_x86_64.S");
        println!("cargo:rustc-cfg=rdsh_has_asm");
    } else if use_asm && target_arch == "aarch64" {
        build.file("native/asm/rdsh_aarch64.S");
        println!("cargo:rustc-cfg=rdsh_has_asm");
    }

    build.compile("rdsh_native");
    println!("cargo:rustc-cfg=rdsh_has_c");
}
