//! Build the tray WebView (Vite) before compiling a supported host:
//! Windows, macOS, or Linux with the opt-in `linux-tray` feature.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let linux_tray = std::env::var_os("CARGO_FEATURE_LINUX_TRAY").is_some();
    if !(os == "windows" || os == "macos" || (os == "linux" && linux_tray)) {
        return;
    }

    if os == "windows" && env == "gnu" {
        emit_windows_gnu_pe_subsystem_flags();
    }

    // Cargo may reuse this compiled script from another checkout.
    let manifest = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"),
    );
    let popover = manifest.join("windows").join("popover");
    println!("cargo:rerun-if-changed={}", popover.join("src").display());
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("index.html").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("package.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("package-lock.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("vite.config.ts").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("components.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("dist").join("index.html").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("dist").join("popover.js").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        popover.join("dist").join("popover.css").display()
    );

    if npm_available() {
        ensure_deps(&popover);
        npm(&popover, &["run", "build"]);
        assert_dist(&popover);
    }
    // The hosts `include_str!` from OUT_DIR, never from the source tree: a
    // read-only checkout (the Nix sandbox) has no dist and cannot take a stub,
    // so the stub goes where cargo lets a build script write.
    let staged =
        PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo")).join("popover");
    std::fs::create_dir_all(&staged).expect("create OUT_DIR/popover");
    if dist_complete(&popover) {
        for name in DIST_FILES {
            std::fs::copy(popover.join("dist").join(name), staged.join(name))
                .unwrap_or_else(|error| panic!("copy {name} into OUT_DIR: {error}"));
        }
    } else {
        write_stub_dist(&staged);
    }
}

const DIST_FILES: [&str; 3] = ["index.html", "popover.js", "popover.css"];

/// Match MSVC's PE OS and subsystem version (6.0 / 6.0) on Windows GNU
/// targets (`x86_64-pc-windows-gnu`, etc.). GNU `ld` defaults to 4.0 / 5.2
/// (Windows XP x64), which makes Vista+ DWM add legacy non-client frame
/// insets around the undecorated tray popover (an unpainted dark rim and
/// inflated `outer_size()` metrics) and marks all Windows binaries as 5.2.
fn emit_windows_gnu_pe_subsystem_flags() {
    for flag in [
        "-Wl,--major-os-version,6",
        "-Wl,--minor-os-version,0",
        "-Wl,--major-subsystem-version,6",
        "-Wl,--minor-subsystem-version,0",
    ] {
        println!("cargo:rustc-link-arg-bins={flag}");
    }
}

fn npm_available() -> bool {
    npm_command()
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn dist_complete(dir: &Path) -> bool {
    DIST_FILES
        .iter()
        .all(|name| dir.join("dist").join(name).is_file())
}

/// A placeholder page for a build without Node: the tray links and says why
/// the popover is empty instead of failing the whole workspace build.
fn write_stub_dist(staged: &Path) {
    let stub: [(&str, &str); 3] = [
        (
            "index.html",
            "<!doctype html><title>ai-usagebar</title><p>popover dist missing: run npm run build in windows/popover</p>\n",
        ),
        ("popover.js", "/* stub */\n"),
        ("popover.css", "/* stub */\n"),
    ];
    for (name, body) in stub {
        std::fs::write(staged.join(name), body)
            .unwrap_or_else(|error| panic!("write stub {name} into OUT_DIR: {error}"));
    }
}

fn ensure_deps(dir: &Path) {
    if dir.join("node_modules").join("vite").exists() {
        return;
    }
    if dir.join("package-lock.json").exists() {
        npm(dir, &["ci"]);
    } else {
        npm(dir, &["install"]);
    }
}

fn assert_dist(dir: &Path) {
    for name in DIST_FILES {
        let path: PathBuf = dir.join("dist").join(name);
        if !path.is_file() {
            panic!(
                "Windows tray UI build did not emit {} — `npm run build` in {}",
                path.display(),
                dir.display()
            );
        }
    }
}

fn npm_command() -> std::process::Command {
    // npm is a .cmd shim on Windows; `Command::new("npm")` cannot spawn it
    // (CreateProcess does not execute .cmd files), so go through cmd /C —
    // exactly like `npm()`. One helper for every caller so the availability
    // probe and the invocation can never disagree again (#229: the probe
    // called npm directly, always failed on Windows, and the release shipped
    // the stub popover).
    if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "npm"]);
        cmd
    } else {
        Command::new("npm")
    }
}

fn npm(dir: &Path, args: &[&str]) {
    let mut command = npm_command();
    let status = command
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|error| panic!("npm {} failed to start: {error}", args.join(" ")));
    if !status.success() {
        panic!(
            "npm {} failed in {} (status {status}). Install Node.js 20.19+ or 22.12+, then retry.",
            args.join(" "),
            dir.display()
        );
    }
}
