use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    let bench = Path::new("../../crates/benchmark/src");
    println!("cargo:rerun-if-changed=../../crates/benchmark/src/runner.rs");
    println!("cargo:rerun-if-changed=../../crates/benchmark/src/lib.rs");
    println!("cargo:rerun-if-changed=../../crates/benchmark/src/json.rs");
    println!("cargo:rerun-if-changed=../../crates/benchmark/src/sha256.rs");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    // HEAD is usually a symbolic ref that does not change on commit: also
    // watch the resolved branch ref and packed-refs so git_commit is current.
    let git_out = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir("../..")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let mut watch = vec![String::from("packed-refs")];
    if let Some(r) = git_out(&["symbolic-ref", "-q", "HEAD"]) {
        watch.push(r);
    }
    for w in &watch {
        if let Some(p) = git_out(&["rev-parse", "--path-format=absolute", "--git-path", w]) {
            if Path::new(&p).exists() {
                println!("cargo:rerun-if-changed={p}");
            }
        }
    }
    println!("cargo:rustc-check-cfg=cfg(has_agent_f_runner)");

    // Agent F's benchmark runner and schema serializer live in crates/benchmark.
    // Detect whether the frozen runner API has landed so the Android crate can
    // compile before the integration merge and switch to it automatically.
    let runner_ready = bench.join("runner.rs").exists()
        && fs::read_to_string(bench.join("lib.rs"))
            .map(|s| s.contains("pub mod runner"))
            .unwrap_or(false)
        && fs::read_to_string(bench.join("json.rs"))
            .map(|s| !s.contains("not yet implemented"))
            .unwrap_or(false);
    if runner_ready {
        println!("cargo:rustc-cfg=has_agent_f_runner");
    }

    let git_commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir("../..")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=BMLLM_GIT_COMMIT={git_commit}");

    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let compiler = Command::new(rustc)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "rustc unknown".to_string());
    println!("cargo:rustc-env=BMLLM_COMPILER={compiler}");
}
