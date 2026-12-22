fn main() {
    println!("cargo:rerun-if-env-changed=BMLLM_MODEL_PATH");
    let path = std::env::var("BMLLM_MODEL_PATH").ok();
    let feature = std::env::var_os("CARGO_FEATURE_EMBED_MODEL").is_some();
    if feature && path.is_none() {
        panic!(
            "embed-model requires BMLLM_MODEL_PATH. Relative paths are resolved against the \
             repository root (the directory containing Cargo.toml); an absolute path is also accepted."
        );
    }
    if let Some(path) = path {
        let p = std::path::Path::new(&path);
        let abs = if p.is_absolute() {
            p.to_path_buf()
        } else {
            let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
            // .../platform/qemu-virt -> repository root is two ancestors up.
            let root = std::path::Path::new(&manifest)
                .ancestors()
                .nth(2)
                .expect("repo root")
                .to_path_buf();
            root.join(p)
        };
        // When embedding, canonicalize so include_bytes!/rerun tracking use the
        // same real path regardless of the caller's shell cwd, and fail early
        // with the resolved path when the file is missing.
        let abs = if feature {
            let resolved = std::fs::canonicalize(&abs).unwrap_or_else(|e| {
                panic!(
                    "BMLLM_MODEL_PATH '{}' not found (resolved against repository root as '{}', canonicalize: {}); \
                     use an absolute path or a repo-root-relative path",
                    path,
                    abs.display(),
                    e
                )
            });
            if !resolved.is_file() {
                panic!(
                    "BMLLM_MODEL_PATH '{}' is not a regular file",
                    resolved.display()
                );
            }
            resolved
        } else {
            abs
        };
        println!("cargo:rerun-if-changed={}", abs.display());
        println!("cargo:rustc-env=BMLLM_MODEL_ABS={}", abs.display());
    }
}
