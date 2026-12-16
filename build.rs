//! Compiles the programs that run in the kernel (`bpf/nixmon.bpf.c`) to a BPF object, which
//! the daemon carries and loads.
//!
//! The compiler is clang, named by `NIXMON_BPF_CLANG` (a clang that is not wrapped for the
//! machine's own target: the object is for the kernel's virtual machine). The folders that
//! hold the kernel's and libbpf's headers are given in `NIXMON_BPF_INCLUDE`, with `:` between.
//! The flake's shell sets both.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    for read in ["bpf/nixmon.bpf.c", "bpf/nixmon.h"] {
        println!("cargo:rerun-if-changed={read}");
    }
    for read in ["NIXMON_BPF_CLANG", "NIXMON_BPF_INCLUDE"] {
        println!("cargo:rerun-if-env-changed={read}");
    }
    let clang = env::var("NIXMON_BPF_CLANG").unwrap_or_else(|_| "clang".into());
    let object = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("nixmon.bpf.o");
    let mut compile = Command::new(&clang);
    compile.args([
        "-target",
        "bpf",
        "-O2",
        "-g",
        "-Wall",
        "-Werror",
        "-D__TARGET_ARCH_x86",
        "-Ibpf",
    ]);
    for folder in env::var("NIXMON_BPF_INCLUDE").unwrap_or_default().split(':') {
        if !folder.is_empty() {
            compile.arg(format!("-I{folder}"));
        }
    }
    compile.args(["-c", "bpf/nixmon.bpf.c", "-o"]).arg(&object);
    let status = compile
        .status()
        .unwrap_or_else(|error| panic!("{clang} could not be started (NIXMON_BPF_CLANG names it): {error}"));
    assert!(
        status.success(),
        "{clang} did not compile bpf/nixmon.bpf.c ({status})"
    );
}
