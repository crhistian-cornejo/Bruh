//! On the Mac, the little piece in Swift (`apple/`) that reaches Apple's model. On Windows, the icon of the program.
use std::{env, path::PathBuf, process::Command};

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap_or_else(|why| panic!("{program}: {why}"));
    assert!(out.status.success(), "{program} {args:?}\n{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn main() {
    println!("cargo:rerun-if-changed=apple");
    println!("cargo:rustc-check-cfg=cfg(apple_eye)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=win");
        embed_resource::compile("win/bruh.rc", embed_resource::NONE).manifest_required().unwrap();
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") { return; }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let arch = if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") { "arm64" } else { "x86_64" };
    let sdk = run("xcrun", &["--sdk", "macosx", "--show-sdk-path"]);
    // A toolchain without Apple's model (an older SDK) builds without this eye.
    if !PathBuf::from(&sdk).join("System/Library/Frameworks/FoundationModels.framework").exists() { return; }
    let lib = out.join("libbruhapple.a");
    run("xcrun", &["swiftc", "-emit-library", "-static", "-parse-as-library", "-O", "-module-name", "bruhapple", "-sdk", &sdk, "-target", &format!("{arch}-apple-macosx14.0"), "-o", lib.to_str().unwrap(), "apple/Eye.swift"]);
    let swiftc = PathBuf::from(run("xcrun", &["--find", "swiftc"]));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", swiftc.parent().unwrap().parent().unwrap().join("lib/swift/macosx").display());
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=bruhapple");
    // The model is new: on a Mac without it, Bruh opens all the same.
    println!("cargo:rustc-link-arg=-Wl,-weak_framework,FoundationModels");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    println!("cargo:rustc-cfg=apple_eye");
}
