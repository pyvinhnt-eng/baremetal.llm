//! Captures git revision, source-tree hash/dirty flag, `rustc -V`, build
//! profile/features/target and a build identifier at compile time.
//! OWNER: Agent F (provenance fields added Phase 16 Agent B).

use std::path::Path;
use std::process::Command;

#[allow(dead_code)]
#[path = "src/sha256.rs"]
mod sha256;
extern crate alloc;

fn bytes(cmd: &mut Command) -> Option<Vec<u8>> {
    let out = cmd.output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn output(cmd: &mut Command) -> Option<String> {
    let stdout = bytes(cmd)?;
    let s = String::from_utf8_lossy(&stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn git_path(repo_root: &str, path: &str) -> Option<String> {
    let p = output(Command::new("git").arg("-C").arg(repo_root).args([
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        path,
    ]))?;
    std::path::Path::new(&p).exists().then_some(p)
}

fn git(repo_root: &str, args: &[&str]) -> Option<String> {
    output(git_command(repo_root).args(args))
}

fn git_command(repo_root: &str) -> Command {
    let mut command = Command::new("git");
    command.args(["--no-optional-locks", "-C", repo_root]);
    command
}

fn source_tree(repo_root: &str, commit: &str) -> Option<(String, bool)> {
    let tree = git(repo_root, &["rev-parse", &format!("{commit}^{{tree}}")])?;
    let status = bytes(git_command(repo_root).args([
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=no",
        "--ignore-submodules=none",
    ]))?;
    if status.is_empty() {
        return Some((tree, false));
    }
    let diff = bytes(git_command(repo_root).args([
        "-c",
        "core.quotePath=true",
        "diff",
        "--binary",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--ignore-submodules=none",
        commit,
        "--",
    ]))?;
    let mut hash = sha256::Sha256::new();
    hash.update(tree.as_bytes());
    hash.update(b"\0");
    hash.update(&diff);
    Some((format!("sha256:{}", sha256::hex(&hash.finalize())), true))
}

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
    let repo_root = format!("{manifest_dir}/../..");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    // `.git/HEAD` usually holds `ref: refs/heads/<branch>` and does not change
    // on commit; also watch the resolved branch ref and packed-refs, or every
    // record built after a commit carries a stale `git_commit`. Uses
    // `--git-path` so linked worktrees (where `.git` is a file) work too.
    for path in ["HEAD", "index", "packed-refs"] {
        if let Some(p) = git_path(&repo_root, path) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    if let Some(r) = git(&repo_root, &["symbolic-ref", "-q", "HEAD"]) {
        if let Some(p) = git_path(&repo_root, &r) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    // A dependency can remain fresh in Cargo while a different crate is
    // edited. Watch tracked files across the checkout, including staged adds.
    if let Some(files) = bytes(git_command(&repo_root).args(["ls-files", "-z"])) {
        for file in files
            .split(|&byte| byte == 0)
            .filter(|file| !file.is_empty())
        {
            if let Ok(file) = std::str::from_utf8(file) {
                println!(
                    "cargo:rerun-if-changed={}",
                    Path::new(&repo_root).join(file).display()
                );
            }
        }
    }
    for var in ["BMLLM_BINARY_SHA256", "BMLLM_BOOT_IMAGE_SHA256"] {
        println!("cargo:rerun-if-env-changed={var}");
    }

    let commit = git(&repo_root, &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    let (tree_hash, dirty) = source_tree(&repo_root, &commit)
        .map(|(hash, dirty)| (hash, if dirty { "true" } else { "false" }))
        .unwrap_or_else(|| ("unknown".to_string(), "unknown"));
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let rustc_version =
        output(Command::new(rustc).arg("-V")).unwrap_or_else(|| "unknown".to_string());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "unknown".to_string());
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    let short: String = commit.chars().take(12).collect();
    let build_id = format!("{version}+g{short}-{profile}");

    let mut features: Vec<String> = std::env::vars()
        .filter_map(|(k, _)| k.strip_prefix("CARGO_FEATURE_").map(str::to_string))
        .map(|name| name.to_ascii_lowercase().replace('_', "-"))
        .collect();
    features.sort();
    let features = if features.is_empty() {
        "none".to_string()
    } else {
        features.join(",")
    };

    let binary_sha = std::env::var("BMLLM_BINARY_SHA256").unwrap_or_else(|_| "unknown".to_string());
    let boot_image_sha =
        std::env::var("BMLLM_BOOT_IMAGE_SHA256").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=BMLLM_GIT_COMMIT={commit}");
    println!("cargo:rustc-env=BMLLM_SOURCE_TREE_HASH={tree_hash}");
    println!("cargo:rustc-env=BMLLM_SOURCE_TREE_DIRTY={dirty}");
    println!("cargo:rustc-env=BMLLM_RUSTC_VERSION={rustc_version}");
    println!("cargo:rustc-env=BMLLM_BUILD_ID={build_id}");
    println!("cargo:rustc-env=BMLLM_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=BMLLM_BUILD_FEATURES={features}");
    println!("cargo:rustc-env=BMLLM_BUILD_TARGET={target}");
    println!("cargo:rustc-env=BMLLM_BINARY_SHA256={binary_sha}");
    println!("cargo:rustc-env=BMLLM_BOOT_IMAGE_SHA256={boot_image_sha}");
}
