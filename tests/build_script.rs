use std::fs;
use std::process::Command;

#[test]
fn reused_build_script_stages_assets_from_the_current_checkout() {
    let root = tempfile::tempdir().unwrap();
    let original = root.path().join("original");
    let current = root.path().join("current");
    let output = root.path().join("out");
    let empty_path = root.path().join("empty-path");
    for dir in [&original, &current, &output, &empty_path] {
        fs::create_dir(dir).unwrap();
    }

    // Compile once as Cargo would in the original checkout. Running a
    // shared artifact later must stage assets from the new checkout instead.
    let script = root
        .path()
        .join(format!("build-script{}", std::env::consts::EXE_SUFFIX));
    let compilation = Command::new(option_env!("RUSTC").unwrap_or("rustc"))
        .args(["--edition=2024", "build.rs", "-o"])
        .arg(&script)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("CARGO_MANIFEST_DIR", &original)
        .output()
        .unwrap();
    assert!(
        compilation.status.success(),
        "build script did not compile: {:?}",
        compilation
    );

    for (checkout, marker) in [(&original, "original"), (&current, "current")] {
        let dist = checkout.join("windows").join("popover").join("dist");
        fs::create_dir_all(&dist).unwrap();
        for name in ["index.html", "popover.js", "popover.css"] {
            fs::write(dist.join(name), format!("{marker}: {name}")).unwrap();
        }
    }
    let run = Command::new(script)
        .env_clear()
        .env("PATH", empty_path)
        .env("CARGO_MANIFEST_DIR", &current)
        .env("CARGO_CFG_TARGET_OS", "linux")
        .env("CARGO_FEATURE_LINUX_TRAY", "1")
        .env("OUT_DIR", &output)
        .current_dir(&current)
        .output()
        .unwrap();
    assert!(run.status.success(), "build script failed: {run:?}");
    for name in ["index.html", "popover.js", "popover.css"] {
        let staged = fs::read_to_string(output.join("popover").join(name)).unwrap();
        assert_eq!(staged, format!("current: {name}"));
    }
}
