//! `bmllm --version` / `-V` print the release version from the repository
//! VERSION file followed by the build-time short git commit.

use std::process::Command;

fn expected_version() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../VERSION"))
        .expect("read repo VERSION")
        .trim()
        .to_string()
}

fn check(flag: &str) {
    let out = Command::new(env!("CARGO_BIN_EXE_bmllm"))
        .arg(flag)
        .output()
        .expect("run bmllm");
    assert!(out.status.success(), "{flag} failed: {:?}", out);
    let stdout = String::from_utf8(out.stdout).expect("utf8");
    let line = stdout.trim_end();
    let prefix = format!("bmllm {} (", expected_version());
    assert!(
        line.starts_with(&prefix) && line.ends_with(')'),
        "unexpected version output: {line:?}"
    );
    let inner = &line[prefix.len()..line.len() - 1];
    assert!(
        inner == "unknown" || (inner.len() >= 7 && inner.chars().all(|c| c.is_ascii_hexdigit())),
        "unexpected commit id: {inner:?}"
    );
}

#[test]
fn version_flags_print_release_version() {
    check("--version");
    check("-V");
}

#[test]
fn version_flag_rejects_extra_arguments() {
    let out = Command::new(env!("CARGO_BIN_EXE_bmllm"))
        .args(["--version", "extra"])
        .output()
        .expect("run bmllm");
    assert!(!out.status.success());
}
