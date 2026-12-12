//! The Windows executable's icon (issue #14): `assets/icons/cadrs.ico` compiled into a resource
//! with MinGW's `windres` and linked into the binary, so Explorer, shortcuts and the taskbar show
//! it. Other targets need nothing here (the window icon is set at run time by
//! `cadrs_app::app_icon`).
//!
//! And which source this build is of: the git branch and commit, as `CADRS_BUILD_BRANCH` and
//! `CADRS_BUILD_COMMIT` for `main.rs` to hand to `cadrs_app::build_info`. The two variables set
//! in the environment win (the release workflow builds a tag, which is no branch; a container
//! may have no git); else git is asked, and outside a checkout both are empty.

use std::path::PathBuf;
use std::process::Command;

/// `git <args>` in this crate's folder: its output's first line, or nothing when it fails.
fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .unwrap_or_default()
}

/// A build variable from the environment, else from git.
fn build_var(name: &str, from_git: impl FnOnce() -> String) -> String {
    println!("cargo:rerun-if-env-changed={name}");
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(from_git)
}

fn build_info() {
    let commit = build_var("CADRS_BUILD_COMMIT", || git(&["rev-parse", "HEAD"]));
    let branch = build_var("CADRS_BUILD_BRANCH", || {
        // A detached HEAD (a tag's checkout) has no branch: its tag, if it is on one.
        match git(&["symbolic-ref", "--short", "-q", "HEAD"]) {
            b if b.is_empty() => git(&["describe", "--tags", "--exact-match"]),
            b => b,
        }
    });
    println!("cargo:rustc-env=CADRS_BUILD_COMMIT={}", commit.trim());
    println!("cargo:rustc-env=CADRS_BUILD_BRANCH={}", branch.trim());
    // git appends to `logs/HEAD` on every commit, checkout, merge and reset, so this script
    // runs again exactly when HEAD moves.
    let log = git(&["rev-parse", "--git-path", "logs/HEAD"]);
    let log = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(log);
    // A path that isn't there would run the script on every build.
    if log.is_file() {
        println!("cargo:rerun-if-changed={}", log.display());
    }
}

fn main() {
    build_info();
    let ico = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/cadrs.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "gnu" {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc = out.join("cadrs.rc");
    let ico = ico.canonicalize().expect("assets/icons/cadrs.ico");
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n",
            ico.display().to_string().replace('\\', "/")
        ),
    )
    .expect("writing cadrs.rc");
    let obj = out.join("cadrs-icon.o");
    // The cross toolchain's windres, else a native one (MSYS2 on Windows).
    let windres = ["x86_64-w64-mingw32-windres", "windres"]
        .into_iter()
        .find(|w| {
            Command::new(w)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        });
    let Some(windres) = windres else {
        println!("cargo:warning=windres not found: cadrs.exe is built without its icon");
        return;
    };
    let ok = Command::new(windres)
        .arg(&rc)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        println!("cargo:warning=windres failed: cadrs.exe is built without its icon");
        return;
    }
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
