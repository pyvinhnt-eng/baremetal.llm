//! Read-only catalogue commands for a host directory of GGUF models.

use model_store::{host::DirStore, InspectLimits, Integrity, ModelCatalog};

pub fn run(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: bmllm models list|inspect|verify <dir>";
    if matches!(args, [flag] if flag == "-h" || flag == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let [command, dir] = args else {
        return Err(USAGE.into());
    };
    if !matches!(command.as_str(), "list" | "inspect" | "verify") {
        return Err(USAGE.into());
    }

    let mut store = DirStore::new(dir);
    let mut models = ModelCatalog::new();
    models
        .discover_in(&mut store, "")
        .map_err(|e| format!("{dir}: {e}"))?;
    let mut failed = false;
    for entry in models.entries() {
        let result = match command.as_str() {
            "list" => {
                println!("{}\t{} bytes", entry.name, entry.size);
                Ok(())
            }
            "inspect" => models
                .inspect(entry.id, Some(&mut store), &InspectLimits::default())
                .map(|info| {
                    println!(
                        "{}\tname={} arch={} quant={} params={} context={} bytes={} tokenizer={}",
                        entry.name,
                        info.name.as_deref().unwrap_or(&entry.name),
                        info.arch.as_deref().unwrap_or("unknown"),
                        info.quant,
                        info.params,
                        info.context_len
                            .map_or_else(|| "unknown".to_string(), |v| v.to_string()),
                        info.file_size,
                        info.tokenizer.as_deref().unwrap_or("unknown"),
                    );
                    if let Some(reason) = info.unsupported_reason {
                        println!("  unsupported: {reason}");
                    }
                }),
            _ => models
                .verify_identity_sha256(entry.id, Some(&mut store))
                .map(|(identity, integrity)| {
                    println!(
                        "{}\t{}\t{}",
                        entry.name,
                        integrity.label(),
                        identity.as_str()
                    );
                    if let Integrity::Mismatch { expected, .. } = integrity {
                        println!("  expected {expected}");
                        failed = true;
                    }
                }),
        };
        if let Err(e) = result {
            eprintln!("{}: {e}", entry.name);
            failed = true;
        }
    }
    if failed {
        return Err(format!("model {command} failed for one or more files"));
    }
    Ok(())
}
