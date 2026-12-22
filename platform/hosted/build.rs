//! Captures the release version (`VERSION` at the repository root) and the
//! short git commit at build time for `bmllm --version`.

use std::path::PathBuf;
use std::process::Command;

fn git_path(repo_root: &PathBuf, path: &str) -> Option<String> {
    let out = Command::new("git")
        .args(["--no-optional-locks", "-C"])
        .arg(repo_root)
        .args(["rev-parse", "--path-format=absolute", "--git-path", path])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    PathBuf::from(&p).exists().then_some(p)
}

fn git_short(repo_root: &PathBuf) -> String {
    let out = Command::new("git")
        .args(["--no-optional-locks", "-C"])
        .arg(repo_root)
        .args(["rev-parse", "--short", "HEAD"])
        .output();
    match out {
        Ok(out) if out.status.success() => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                "unknown".to_string()
            } else {
                s
            }
        }
        _ => "unknown".to_string(),
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let repo_root = manifest_dir
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| manifest_dir.join("../.."));
    let version_path = repo_root.join("VERSION");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", version_path.display());
    for path in ["HEAD", "index", "packed-refs"] {
        if let Some(p) = git_path(&repo_root, path) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    if let Ok(out) = Command::new("git")
        .args(["--no-optional-locks", "-C"])
        .arg(&repo_root)
        .args(["symbolic-ref", "-q", "HEAD"])
        .output()
    {
        if out.status.success() {
            let branch = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some(p) = git_path(&repo_root, &branch) {
                println!("cargo:rerun-if-changed={p}");
            }
        }
    }

    let version = std::fs::read_to_string(&version_path)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    let short = git_short(&repo_root);
    println!("cargo:rustc-env=BMLLM_VERSION={version}");
    println!("cargo:rustc-env=BMLLM_GIT_COMMIT_SHORT={short}");
}
