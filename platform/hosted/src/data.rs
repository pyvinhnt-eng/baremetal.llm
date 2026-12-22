//! `bmllm data <dir> list|show|gc` — inspect persisted application data on
//! the host through the `std::fs` [`FileStore`] adapter.

use std::fmt;
use std::io::Write;

use persist::adapters;
use persist::{BenchSummary, LogLevel, LogRecord, Quotas, Store as PersistStore};
use platform_hosted::FsFileStore;

pub const USAGE: &str = "\
usage:
  bmllm data <dir> list
  bmllm data <dir> show [all|settings|prefs|model|conversations|benchmarks|logs|issues]
  bmllm data <dir> show conversation <id>
  bmllm data <dir> gc";

pub fn run(args: &[String]) -> Result<(), String> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_to(args, &mut lock)
}

fn line(out: &mut dyn Write, args: fmt::Arguments<'_>) -> Result<(), String> {
    writeln!(out, "{args}").map_err(|e| format!("write error: {e}"))
}

pub fn run_to(args: &[String], out: &mut dyn Write) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return line(out, format_args!("{USAGE}"));
    }
    if args.len() < 2 || args[0].starts_with('-') {
        return Err(USAGE.to_string());
    }
    let dir = &args[0];
    match args[1].as_str() {
        "list" if args.len() == 2 => cmd_list(dir, out),
        "show" => cmd_show(dir, &args[2..], out),
        "gc" if args.len() == 2 => cmd_gc(dir, out),
        _ => Err(USAGE.to_string()),
    }
}

fn theme_label(id: u8) -> &'static str {
    match id {
        adapters::theme_ids::PHOSPHOR_GREEN => "phosphor-green",
        adapters::theme_ids::AMBER_TERMINAL => "amber-terminal",
        adapters::theme_ids::MONOCHROME => "monochrome",
        adapters::theme_ids::CYBERPUNK => "cyberpunk",
        _ => "unknown",
    }
}

fn font_label(id: u8) -> &'static str {
    match id {
        adapters::font_ids::AUTO => "auto",
        adapters::font_ids::SMALL => "small",
        adapters::font_ids::LARGE => "large",
        _ => "unknown",
    }
}

fn template_label(id: u8) -> &'static str {
    if adapters::template_id_is_known(id) {
        adapters::template_from_id(id).name()
    } else {
        "unknown"
    }
}

fn level_label(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Info => "INFO",
        LogLevel::Warn => "WARN",
        LogLevel::Error => "ERROR",
    }
}

fn print_issues(store: &PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    let issues = store.issues();
    if issues.is_empty() {
        return line(out, format_args!("issues: none"));
    }
    line(out, format_args!("issues: {}", issues.len()))?;
    for issue in issues {
        line(
            out,
            format_args!("  {}: {}", issue.path, issue.kind.ui_message()),
        )?;
    }
    Ok(())
}

fn cmd_list(dir: &str, out: &mut dyn Write) -> Result<(), String> {
    let mut fs = FsFileStore::new(dir);
    let mut store = PersistStore::open(&mut fs, Quotas::default());
    line(out, format_args!("root: {dir}"))?;

    match store.load_settings() {
        Ok(Some(_)) => line(out, format_args!("settings: present"))?,
        Ok(None) => line(out, format_args!("settings: absent"))?,
        Err(error) => line(
            out,
            format_args!("settings: error ({})", error.ui_message()),
        )?,
    }
    match store.load_prefs() {
        Ok(Some(_)) => line(out, format_args!("prefs: present"))?,
        Ok(None) => line(out, format_args!("prefs: absent"))?,
        Err(error) => line(out, format_args!("prefs: error ({})", error.ui_message()))?,
    }
    match store.load_model() {
        Ok(Some(model)) => line(
            out,
            format_args!(
                "model: {} ({} {})",
                model.model_id,
                model.quant,
                model.source.name()
            ),
        )?,
        Ok(None) => line(out, format_args!("model: absent"))?,
        Err(error) => line(out, format_args!("model: error ({})", error.ui_message()))?,
    }
    match store.list_conversations() {
        Ok(conversations) => {
            line(out, format_args!("conversations: {}", conversations.len()))?;
            for info in conversations {
                line(
                    out,
                    format_args!(
                        "  c{:08x} updated={} model={} title={:?}",
                        info.id, info.updated, info.model_id, info.title
                    ),
                )?;
            }
        }
        Err(error) => line(
            out,
            format_args!("conversations: error ({})", error.ui_message()),
        )?,
    }
    match store.load_benchmarks() {
        Ok(history) => {
            line(out, format_args!("benchmarks: {}", history.len()))?;
            for (id, bench) in history {
                line(
                    out,
                    format_args!(
                        "  b{:08x} ts={} {} {} {}w prefill={:.2}tok/s decode={:.2}tok/s ttft={:.2}ms {}",
                        id,
                        bench.timestamp,
                        bench.model_name,
                        bench.quant,
                        bench.workers,
                        bench.prefill_tok_s,
                        bench.decode_tok_s,
                        bench.ttft_ms,
                        bench.evidence
                    ),
                )?;
            }
        }
        Err(error) => line(
            out,
            format_args!("benchmarks: error ({})", error.ui_message()),
        )?,
    }
    match store.load_logs() {
        Ok(logs) => {
            line(out, format_args!("logs: {} records", logs.len()))?;
        }
        Err(error) => line(out, format_args!("logs: error ({})", error.ui_message()))?,
    }
    print_issues(&store, out)
}

fn show_settings(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.load_settings() {
        Ok(Some(s)) => {
            line(out, format_args!("[settings]"))?;
            line(out, format_args!("  temperature: {}", s.temperature))?;
            line(out, format_args!("  top_k: {}", s.top_k))?;
            line(out, format_args!("  top_p: {}", s.top_p))?;
            line(out, format_args!("  seed: {}", s.seed))?;
            line(out, format_args!("  context_len: {}", s.context_len))?;
            line(out, format_args!("  max_new_tokens: {}", s.max_new_tokens))?;
            line(out, format_args!("  workers: {}", s.workers))?;
            line(out, format_args!("  backend: {}", s.backend))?;
            line(out, format_args!("  stop_at_eos: {}", s.stop_at_eos))?;
        }
        Ok(None) => line(out, format_args!("[settings] absent"))?,
        Err(error) => line(
            out,
            format_args!("[settings] error: {}", error.ui_message()),
        )?,
    }
    Ok(())
}

fn show_prefs(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.load_prefs() {
        Ok(Some(p)) => {
            line(out, format_args!("[prefs]"))?;
            line(
                out,
                format_args!("  theme: {} ({})", p.theme, theme_label(p.theme)),
            )?;
            line(
                out,
                format_args!("  font: {} ({})", p.font, font_label(p.font)),
            )?;
            line(
                out,
                format_args!("  telemetry_refresh_ms: {}", p.telemetry_refresh_ms),
            )?;
            line(
                out,
                format_args!("  pacing_interval_s: {}", p.pacing_interval_s),
            )?;
            line(
                out,
                format_args!("  keyboard_large_targets: {}", p.keyboard_large_targets),
            )?;
            line(out, format_args!("  split_pane: {}", p.split_pane))?;
            line(out, format_args!("  ui_enabled: {}", p.ui_enabled))?;
            line(out, format_args!("  bench_model: {}", p.bench_model))?;
            line(out, format_args!("  warmup_runs: {}", p.warmup_runs))?;
            line(out, format_args!("  measured_runs: {}", p.measured_runs))?;
            line(out, format_args!("  prompt_tokens: {}", p.prompt_tokens))?;
            line(out, format_args!("  output_tokens: {}", p.output_tokens))?;
        }
        Ok(None) => line(out, format_args!("[prefs] absent"))?,
        Err(error) => line(out, format_args!("[prefs] error: {}", error.ui_message()))?,
    }
    Ok(())
}

fn show_model(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.load_model() {
        Ok(Some(m)) => {
            line(out, format_args!("[model]"))?;
            line(out, format_args!("  model_id: {}", m.model_id))?;
            line(out, format_args!("  quant: {}", m.quant))?;
            line(
                out,
                format_args!("  source: {} ({})", m.source.name(), m.source as u8),
            )?;
            line(out, format_args!("  sha256: {}", m.sha256_hex))?;
        }
        Ok(None) => line(out, format_args!("[model] absent"))?,
        Err(error) => line(out, format_args!("[model] error: {}", error.ui_message()))?,
    }
    Ok(())
}

fn show_conversation(
    store: &mut PersistStore<'_>,
    id: u32,
    out: &mut dyn Write,
) -> Result<(), String> {
    match store.load_conversation(id) {
        Ok(Some(c)) => {
            line(out, format_args!("[conversation] c{id:08x}"))?;
            line(out, format_args!("  title: {:?}", c.title))?;
            line(out, format_args!("  model_id: {}", c.model_id))?;
            line(
                out,
                format_args!(
                    "  template: {} ({})",
                    c.template,
                    template_label(c.template)
                ),
            )?;
            line(out, format_args!("  created: {}", c.created))?;
            line(out, format_args!("  updated: {}", c.updated))?;
            line(out, format_args!("  messages: {}", c.messages.len()))?;
            for (i, message) in c.messages.iter().enumerate() {
                line(
                    out,
                    format_args!(
                        "  [{i}] role={} text={:?} tokens={:?}",
                        match message.role {
                            persist::Role::System => "system",
                            persist::Role::User => "user",
                            persist::Role::Assistant => "assistant",
                        },
                        message.text,
                        message.token_ids
                    ),
                )?;
            }
        }
        Ok(None) => line(out, format_args!("[conversation] c{id:08x} absent"))?,
        Err(error) => line(
            out,
            format_args!("[conversation] c{id:08x} error: {}", error.ui_message()),
        )?,
    }
    Ok(())
}

fn show_conversations(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.list_conversations() {
        Ok(conversations) if conversations.is_empty() => {
            line(out, format_args!("[conversations] none"))
        }
        Ok(conversations) => {
            for info in conversations {
                show_conversation(store, info.id, out)?;
            }
            Ok(())
        }
        Err(error) => line(
            out,
            format_args!("[conversations] error: {}", error.ui_message()),
        ),
    }
}

fn show_benchmarks(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.load_benchmarks() {
        Ok(history) if history.is_empty() => line(out, format_args!("[benchmarks] none")),
        Ok(history) => {
            for (id, b) in history {
                show_benchmark(id, &b, out)?;
            }
            Ok(())
        }
        Err(error) => line(
            out,
            format_args!("[benchmarks] error: {}", error.ui_message()),
        ),
    }
}

fn show_benchmark(id: u32, b: &BenchSummary, out: &mut dyn Write) -> Result<(), String> {
    line(out, format_args!("[benchmark] b{id:08x}"))?;
    line(out, format_args!("  timestamp: {}", b.timestamp))?;
    line(out, format_args!("  model_name: {}", b.model_name))?;
    line(out, format_args!("  model_sha256: {}", b.model_sha256))?;
    line(out, format_args!("  quant: {}", b.quant))?;
    line(out, format_args!("  backend: {}", b.backend))?;
    line(out, format_args!("  workers: {}", b.workers))?;
    line(out, format_args!("  prompt_tokens: {}", b.prompt_tokens))?;
    line(out, format_args!("  output_tokens: {}", b.output_tokens))?;
    line(out, format_args!("  prefill_tok_s: {}", b.prefill_tok_s))?;
    line(out, format_args!("  decode_tok_s: {}", b.decode_tok_s))?;
    line(out, format_args!("  ttft_ms: {}", b.ttft_ms))?;
    line(out, format_args!("  evidence: {}", b.evidence))?;
    line(out, format_args!("  build_id: {}", b.build_id))
}

fn show_logs(store: &mut PersistStore<'_>, out: &mut dyn Write) -> Result<(), String> {
    match store.load_logs() {
        Ok(logs) if logs.is_empty() => line(out, format_args!("[logs] none")),
        Ok(logs) => {
            line(out, format_args!("[logs] {}", logs.len()))?;
            for (i, record) in logs.iter().enumerate() {
                show_log(i, record, out)?;
            }
            Ok(())
        }
        Err(error) => line(out, format_args!("[logs] error: {}", error.ui_message())),
    }
}

fn show_log(index: usize, record: &LogRecord, out: &mut dyn Write) -> Result<(), String> {
    line(
        out,
        format_args!(
            "  [{index}] ts={} level={} text={:?}",
            record.ts,
            level_label(record.level),
            record.text
        ),
    )
}

fn cmd_show(dir: &str, targets: &[String], out: &mut dyn Write) -> Result<(), String> {
    let mut all = false;
    let mut settings = false;
    let mut prefs = false;
    let mut model = false;
    let mut conversations = false;
    let mut benchmarks = false;
    let mut logs = false;
    let mut conversation_id = None;
    let mut i = 0;
    if targets.is_empty() {
        all = true;
    }
    while i < targets.len() {
        match targets[i].as_str() {
            "all" => all = true,
            "settings" => settings = true,
            "prefs" => prefs = true,
            "model" => model = true,
            "conversations" => conversations = true,
            "benchmarks" => benchmarks = true,
            "logs" => logs = true,
            "issues" => {}
            "conversation" => {
                i += 1;
                let raw = targets
                    .get(i)
                    .ok_or_else(|| "show conversation requires an id\n".to_string() + USAGE)?;
                let id = raw
                    .parse::<u32>()
                    .map_err(|_| format!("invalid conversation id: {raw}"))?;
                conversation_id = Some(id);
            }
            other => {
                return Err(format!("unknown show target: {other}\n{USAGE}"));
            }
        }
        i += 1;
    }
    if all {
        settings = true;
        prefs = true;
        model = true;
        conversations = true;
        benchmarks = true;
        logs = true;
    }

    let mut fs = FsFileStore::new(dir);
    let mut store = PersistStore::open(&mut fs, Quotas::default());
    if settings {
        show_settings(&mut store, out)?;
    }
    if prefs {
        show_prefs(&mut store, out)?;
    }
    if model {
        show_model(&mut store, out)?;
    }
    if let Some(id) = conversation_id {
        show_conversation(&mut store, id, out)?;
    }
    if conversations {
        show_conversations(&mut store, out)?;
    }
    if benchmarks {
        show_benchmarks(&mut store, out)?;
    }
    if logs {
        show_logs(&mut store, out)?;
    }
    print_issues(&store, out)
}

fn cmd_gc(dir: &str, out: &mut dyn Write) -> Result<(), String> {
    let mut fs = FsFileStore::new(dir);
    let mut store = PersistStore::open(&mut fs, Quotas::default());
    let report = store
        .gc()
        .map_err(|error| format!("gc failed: {}", error.ui_message()))?;
    line(
        out,
        format_args!(
            "[gc] benchmarks_evicted={} log_segments_evicted={}",
            report.benchmarks_evicted, report.log_segments_evicted
        ),
    )?;
    print_issues(&store, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use persist::{
        BenchSummary, ConversationRecord, InferenceSettings, LogRecord, ModelSelection,
        ModelSource, Role, Store, UiPrefs,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use storage_api::{FileStore, StorageError};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "bmllm-data-test-{}-{}-{name}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }

        fn arg(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run_cli(args: &[&str]) -> Result<String, String> {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        let mut output = Vec::new();
        run_to(&owned, &mut output)?;
        Ok(String::from_utf8(output).unwrap())
    }

    fn fill_store(dir: &str) {
        let mut fs = FsFileStore::new(dir);
        let mut store = Store::open(&mut fs, Quotas::default());
        let settings = InferenceSettings {
            temperature: 0.7,
            top_k: 37,
            top_p: 0.93,
            seed: 42,
            context_len: 1024,
            max_new_tokens: 128,
            workers: 2,
            backend: 1,
            stop_at_eos: false,
        };
        store.save_settings(&settings).unwrap();
        store
            .save_prefs(&UiPrefs {
                theme: 3,
                font: 2,
                ..UiPrefs::default()
            })
            .unwrap();
        store
            .save_model(&ModelSelection {
                model_id: "models/stories.gguf".into(),
                quant: "Q4_0".into(),
                source: ModelSource::Filesystem,
                sha256_hex: "ab".repeat(32),
            })
            .unwrap();
        let mut chat = ConversationRecord::new_chat(
            7,
            "CLI chat",
            "models/stories.gguf",
            inference_core::chat::ChatTemplate::ChatMl,
            11,
            12,
        );
        chat.push_message(Role::System, "Be brief.", vec![]);
        chat.push_message(Role::User, "Hello", vec![0, 127, 128]);
        chat.push_message(Role::Assistant, "Hi!", vec![20, 21, 2]);
        store.save_conversation(&chat).unwrap();
        store
            .append_benchmark(&BenchSummary {
                timestamp: 99,
                model_name: "stories".into(),
                model_sha256: "ab".repeat(32),
                quant: "Q4_0".into(),
                backend: "scalar".into(),
                workers: 2,
                prompt_tokens: 32,
                output_tokens: 64,
                prefill_tok_s: 41.5,
                decode_tok_s: 7.25,
                ttft_ms: 52.75,
                evidence: "host-development".into(),
                build_id: "debug".into(),
            })
            .unwrap();
        store
            .append_log(&LogRecord {
                ts: 5,
                level: LogLevel::Warn,
                text: "hello log".into(),
            })
            .unwrap();
        store
            .append_log(&LogRecord {
                ts: 6,
                level: LogLevel::Info,
                text: "second".into(),
            })
            .unwrap();
    }

    #[test]
    fn fs_store_is_atomic_validating_and_leaves_no_temp_files() {
        let tmp = TempDir::new("fsstore");
        let mut fs = FsFileStore::new(tmp.path());
        assert!(fs.list("").unwrap().is_empty());
        assert_eq!(
            fs.write_atomic("../escape", b"x"),
            Err(StorageError::BadPath)
        );
        assert_eq!(fs.write_atomic("/abs", b"x"), Err(StorageError::BadPath));
        assert_eq!(fs.create_dir_all("a/b"), Ok(()));
        assert_eq!(fs.write_atomic("a/b/f.bin", b"old"), Ok(()));
        assert_eq!(fs.size("a/b/f.bin"), Ok(3));
        assert_eq!(fs.read_all("a/b/f.bin"), Ok(b"old".to_vec()));
        let mut buf = [0u8; 2];
        assert_eq!(fs.read_at("a/b/f.bin", 1, &mut buf), Ok(2));
        assert_eq!(&buf, b"ld");
        assert_eq!(fs.read_at("a/b/f.bin", 3, &mut buf), Ok(0));
        assert_eq!(fs.write_atomic("a/b/f.bin", b"new-data"), Ok(()));
        assert_eq!(fs.read_all("a/b/f.bin"), Ok(b"new-data".to_vec()));
        let names: Vec<String> = fs
            .list("a/b")
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, vec!["f.bin".to_string()]);
        assert_eq!(fs.remove("a/b/f.bin"), Ok(()));
        assert_eq!(fs.remove("a/b/f.bin"), Err(StorageError::NotFound));
        assert_eq!(fs.read_all("a/b/f.bin"), Err(StorageError::NotFound));
    }

    #[test]
    fn data_cli_lists_shows_quarantines_and_gcs() {
        let tmp = TempDir::new("cli");
        let dir = tmp.arg();
        let d = dir.as_str();
        fill_store(d);

        let listed = run_cli(&[d, "list"]).unwrap();
        assert!(listed.contains("settings: present"), "{listed}");
        assert!(listed.contains("prefs: present"), "{listed}");
        assert!(
            listed.contains("model: models/stories.gguf (Q4_0 filesystem)"),
            "{listed}"
        );
        assert!(listed.contains("conversations: 1"), "{listed}");
        assert!(listed.contains("c00000007"), "{listed}");
        assert!(listed.contains("benchmarks: 1"), "{listed}");
        assert!(listed.contains("b00000001"), "{listed}");
        assert!(listed.contains("logs: 2 records"), "{listed}");
        assert!(listed.contains("issues: none"), "{listed}");

        let shown = run_cli(&[d, "show"]).unwrap();
        assert!(shown.contains("[settings]"), "{shown}");
        assert!(shown.contains("temperature: 0.7"), "{shown}");
        assert!(shown.contains("[prefs]"), "{shown}");
        assert!(shown.contains("theme: 3 (cyberpunk)"), "{shown}");
        assert!(shown.contains("font: 2 (large)"), "{shown}");
        assert!(shown.contains("[model]"), "{shown}");
        assert!(shown.contains("sha256: abab"), "{shown}");
        assert!(shown.contains("[conversation] c00000007"), "{shown}");
        assert!(shown.contains("template: 1 (chatml)"), "{shown}");
        assert!(shown.contains("messages: 3"), "{shown}");
        assert!(shown.contains("tokens=[0, 127, 128]"), "{shown}");
        assert!(shown.contains("[benchmark] b00000001"), "{shown}");
        assert!(shown.contains("evidence: host-development"), "{shown}");
        assert!(shown.contains("[logs] 2"), "{shown}");
        assert!(shown.contains("level=WARN text=\"hello log\""), "{shown}");
        assert!(shown.contains("issues: none"), "{shown}");

        let conv = run_cli(&[d, "show", "conversation", "7"]).unwrap();
        assert!(conv.contains("[conversation] c00000007"), "{conv}");
        assert!(!conv.contains("[settings]"), "{conv}");
        let model = run_cli(&[d, "show", "model"]).unwrap();
        assert!(model.contains("model_id: models/stories.gguf"), "{model}");

        // Corrupt settings on disk: list quarantines it and keeps other data.
        let mut fs = FsFileStore::new(&dir);
        fs.write_atomic(persist::SETTINGS_PATH, b"not a record")
            .unwrap();
        let after = run_cli(&[d, "list"]).unwrap();
        assert!(after.contains("settings: absent"), "{after}");
        assert!(after.contains("prefs: present"), "{after}");
        assert!(
            after.contains("moved damaged data to quarantine"),
            "{after}"
        );
        assert_eq!(fs.size(persist::SETTINGS_PATH), Err(StorageError::NotFound));
        assert_eq!(
            fs.read_all("bmllm/quarantine/settings.bin"),
            Ok(b"not a record".to_vec())
        );
        assert!(!fs.read_all("bmllm/prefs.bin").unwrap().is_empty());

        let gc = run_cli(&[d, "gc"]).unwrap();
        assert!(
            gc.contains("[gc] benchmarks_evicted=0 log_segments_evicted=0"),
            "{gc}"
        );

        assert!(run_cli(&[d, "show", "bogus"]).is_err());
        assert!(run_cli(&[d]).is_err());
        assert!(run_cli(&["--help", "x"]).unwrap().contains("usage:"));
    }

    #[test]
    fn data_cli_gc_evicts_history_to_quota() {
        // Quotas are defaults in the CLI; verify gc reports a clean store and
        // that a hand-built oversized history is trimmed when entries exceed
        // the default 128-entry limit.
        let tmp = TempDir::new("gc");
        let dir = tmp.arg();
        let d = dir.as_str();
        let mut fs = FsFileStore::new(d);
        let record = BenchSummary {
            timestamp: 1,
            model_name: "m".into(),
            model_sha256: String::new(),
            quant: "Q4_0".into(),
            backend: "scalar".into(),
            workers: 1,
            prompt_tokens: 1,
            output_tokens: 1,
            prefill_tok_s: 1.0,
            decode_tok_s: 1.0,
            ttft_ms: 1.0,
            evidence: "host-development".into(),
            build_id: "debug".into(),
        };
        {
            let mut store = Store::open(&mut fs, Quotas::default());
            for _ in 0..130 {
                store.append_benchmark(&record).unwrap();
            }
        }
        // Simulate an interrupted cleanup leaving two older entries behind.
        fs.create_dir_all(persist::BENCH_DIR).unwrap();
        for id in [1u32, 2] {
            fs.write_atomic(
                &format!("bmllm/bench/b{id:08x}.bin"),
                &record.encode().unwrap(),
            )
            .unwrap();
        }
        let gc = run_cli(&[d, "gc"]).unwrap();
        assert!(gc.contains("benchmarks_evicted=2"), "{gc}");
        let listed = run_cli(&[d, "list"]).unwrap();
        assert!(listed.contains("benchmarks: 128"), "{listed}");
    }
}
