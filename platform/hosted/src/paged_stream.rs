// Streaming demonstration of the bounded paged weight provider (Phase 20F).
// Included from `paged.rs`; owned by workstream P (`platform/hosted/src/paged*.rs`).

use crate::FsFileStore;
use model_format::{parse_shard_file_name, shard_file_name};
use platform_api::WorkerPool;
use paged_weights::{
    CacheConfig, FileStoreShards, HeaderLimits, IntegrityPolicy, PagedWeights, RowSpan, TensorId,
};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use storage_api::FileStore;
use std::time::Instant;

const STREAM_USAGE: &str = "\
usage:
  bmllm paged-bench --model M [--budget-mib N] [--frame-kib N]
                    [--verify none|sha256]
  Streams every 2-D matrix of M through the bounded row-range PagedWeights
  cache, verifying every pinned row range byte-for-byte against the shard
  bytes read directly from disk (never the whole file in memory).
  Defaults: budget 4 MiB, frame 64 KiB, verify none.";

struct StreamOpts {
    model: Option<String>,
    budget_mib: u64,
    frame_kib: usize,
    verify: String,
    help: bool,
}

fn stream_parse_args(args: &[String]) -> Result<StreamOpts, String> {
    let mut o = StreamOpts {
        model: None,
        budget_mib: 4,
        frame_kib: 64,
        verify: "none".to_string(),
        help: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        let mut take = |flag: &str| -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match a {
            "-h" | "--help" => o.help = true,
            "--model" | "-m" => o.model = Some(take(a)?),
            "--budget-mib" => {
                let v = take(a)?;
                o.budget_mib = v
                    .parse::<u64>()
                    .map_err(|_| format!("invalid value for {a}: {v}"))?;
            }
            "--frame-kib" | "--block-kib" => {
                let v = take(a)?;
                o.frame_kib = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid value for {a}: {v}"))?;
            }
            "--verify" => o.verify = take(a)?,
            other => {
                return Err(format!(
                    "unknown paged-bench option: {other}\n{STREAM_USAGE}"
                ));
            }
        }
        i += 1;
    }
    if !matches!(o.verify.as_str(), "none" | "sha256") {
        return Err(format!(
            "invalid --verify {}: use none|sha256",
            o.verify
        ));
    }
    Ok(o)
}

struct StreamReport {
    pub shards: usize,
    pub file_bytes: u64,
    pub matrices: usize,
    pub matrix_bytes: u64,
    pub tiles: u64,
    pub bytes_verified: u64,
    pub open_ms: f64,
    pub stream_ms: f64,
}

fn resolve_shards(
    model_path: &str,
) -> Result<(PathBuf, Vec<String>, Vec<PathBuf>), String> {
    let path = Path::new(model_path);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("bad model path: {model_path}"))?;
    if let Some(parsed) = parse_shard_file_name(filename) {
        if parsed.count > 1 {
            let mut names = Vec::new();
            let mut abs = Vec::new();
            for i in 1..=parsed.count {
                let name = shard_file_name(parsed.base, i, parsed.count)
                    .ok_or_else(|| format!("bad split shard name for {model_path}"))?;
                abs.push(parent.join(&name));
                names.push(name);
            }
            return Ok((parent, names, abs));
        }
    }
    Ok((
        parent,
        vec![filename.to_string()],
        vec![path.to_path_buf()],
    ))
}

fn read_sidecar(path: &Path) -> Result<Option<String>, String> {
    let sidecar = PathBuf::from(format!("{}.sha256", path.display()));
    let text = match std::fs::read_to_string(&sidecar) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read sidecar {}: {e}", sidecar.display())),
    };
    let token = text
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("empty sidecar {}", sidecar.display()))?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("malformed sidecar {}", sidecar.display()));
    }
    Ok(Some(token.to_ascii_lowercase()))
}

fn read_file_range(file: &mut File, offset: u64, buf: &mut [u8]) -> Result<(), String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("verify seek failed: {e}"))?;
    file.read_exact(buf)
        .map_err(|e| format!("verify read failed: {e}"))
}

fn stream_model(opts: &StreamOpts) -> Result<StreamReport, String> {
    let model_path = opts
        .model
        .as_deref()
        .ok_or_else(|| format!("missing --model M\n{STREAM_USAGE}"))?;
    if opts.budget_mib == 0 || opts.frame_kib == 0 {
        return Err("--budget-mib and --frame-kib must be >= 1".to_string());
    }
    let budget_bytes = opts.budget_mib.saturating_mul(1024 * 1024);
    let frame_bytes = opts
        .frame_kib
        .checked_mul(1024)
        .ok_or_else(|| "--frame-kib overflow".to_string())?;
    let frame_u32 = u32::try_from(frame_bytes)
        .map_err(|_| "--frame-kib exceeds u32::MAX bytes".to_string())?;

    let (root, shard_names, shard_paths) = resolve_shards(model_path)?;
    let mut fs_store = FsFileStore::new(&root);
    let limits = HeaderLimits::default();
    let config = CacheConfig {
        budget_bytes,
        max_frame_bytes: frame_u32,
    };
    let expected_owned: Vec<Option<String>> = if opts.verify == "sha256" {
        shard_paths
            .iter()
            .map(|p| read_sidecar(p))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };

    let t_open = Instant::now();
    let (provider, integrities) = if opts.verify == "sha256" {
        let expected_refs: Vec<Option<&str>> =
            expected_owned.iter().map(|v| v.as_deref()).collect();
        let (p, integrities) = PagedWeights::open_verified(
            Box::new(FileStoreShards::new(&mut fs_store, shard_names)),
            config,
            &limits,
            &expected_refs,
            IntegrityPolicy::AllowUnverified,
        )
        .map_err(|e| format!("paged open/verify error: {e}"))?;
        (p, Some(integrities))
    } else {
        let p = PagedWeights::open(
            Box::new(FileStoreShards::new(&mut fs_store, shard_names)),
            config,
            &limits,
        )
        .map_err(|e| format!("paged open error: {e}"))?;
        (p, None)
    };
    let open_ms = t_open.elapsed().as_secs_f64() * 1e3;
    let mut provider = provider;

    let mut files: Vec<File> = Vec::new();
    for p in &shard_paths {
        files.push(File::open(p).map_err(|e| format!("cannot open {}: {e}", p.display()))?);
    }
    let file_bytes: u64 = provider
        .header()
        .shard_sizes()
        .iter()
        .copied()
        .sum();
    let tensor_count = provider.header().tensor_count();
    let matrix_count = provider
        .header()
        .descriptors()
        .iter()
        .filter(|d| d.matrix.is_some())
        .count();
    let matrix_bytes: u64 = provider
        .header()
        .descriptors()
        .iter()
        .filter(|d| d.matrix.is_some())
        .map(|d| d.len)
        .sum();

    println!(
        "paged-bench model={model_path} shards={} file_bytes={file_bytes} tensors={tensor_count} matrices={matrix_count} matrix_bytes={matrix_bytes} budget_bytes={budget_bytes} frame_bytes={frame_bytes} verify={}",
        shard_paths.len(),
        opts.verify
    );
    if let Some(integrities) = &integrities {
        for (i, integ) in integrities.iter().enumerate() {
            let status = if integ.is_verified() {
                "verified"
            } else {
                "unverified"
            };
            println!(
                "integrity shard={i} status={status} sha256={}",
                integ.sha256()
            );
        }
    }

    let mut cmp_buf = vec![0u8; frame_bytes];
    let mut tiles = 0u64;
    let mut bytes_verified = 0u64;
    let mut rows_verified = 0u64;
    let t_stream = Instant::now();
    let descriptors: Vec<_> = provider.header().descriptors().to_vec();
    for (idx, desc) in descriptors.iter().enumerate() {
        let Some(md) = desc.matrix else {
            continue;
        };
        let rb = md.row_bytes as usize;
        let tile_rows = (frame_bytes / rb.max(1)).max(1);
        let tile_rows = u32::try_from(tile_rows).unwrap_or(u32::MAX);
        let mut start = 0u32;
        while start < md.rows {
            let end = start.saturating_add(tile_rows).min(md.rows);
            let lease = provider
                .pin_rows(
                    &[RowSpan {
                        tensor: TensorId(idx as u32),
                        start_row: start,
                        end_row: end,
                    }],
                    &(),
                )
                .map_err(|e| {
                    format!(
                        "pin_rows failed for {} rows {start}..{end} (frame {frame_bytes} B, row {rb} B): {e}",
                        desc.name
                    )
                })?;
            let mat = lease.matrix(0);
            let expected_rows = (end - start) as usize;
            if mat.rows() != expected_rows
                || mat.cols() != md.cols as usize
                || mat.ty() != md.ty
            {
                return Err(format!("pinned tile shape mismatch for {}", desc.name));
            }
            let len = mat.data().len();
            let offset = desc
                .offset
                .checked_add(u64::from(start) * u64::from(md.row_bytes))
                .ok_or_else(|| format!("offset overflow for {}", desc.name))?;
            read_file_range(
                &mut files[desc.shard as usize],
                offset,
                &mut cmp_buf[..len],
            )?;
            if mat.data() != &cmp_buf[..len] {
                return Err(format!(
                    "weight byte mismatch for {} rows {start}..{end} at shard {} offset {offset}",
                    desc.name, desc.shard
                ));
            }
            tiles += 1;
            bytes_verified = bytes_verified.saturating_add(len as u64);
            rows_verified = rows_verified.saturating_add(u64::from(end - start));
            start = end;
        }
    }
    let stream_ms = t_stream.elapsed().as_secs_f64() * 1e3;
    if bytes_verified != matrix_bytes {
        return Err(format!(
            "streamed {bytes_verified} bytes but matrices total {matrix_bytes} bytes"
        ));
    }

    let stats = provider.stats();
    let resident = provider.resident_bytes();
    println!(
        "weights_verified: bytes={bytes_verified} rows={rows_verified} row_ranges={tiles} mismatches=0"
    );
    println!(
        "open_ms={open_ms:.3} stream_ms={stream_ms:.3} read_amplification={:.4}",
        if stats.bytes_requested == 0 {
            0.0
        } else {
            stats.bytes_read as f64 / stats.bytes_requested as f64
        }
    );
    println!(
        "paged_stats: hits={} misses={} evictions={} bytes_requested={} bytes_read={} reads={} max_read_bytes={} cache_live_bytes={} pinned_bytes={} pinned_peak_bytes={} frames={} metadata_bytes={} small_weight_bytes={}",
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.bytes_requested,
        stats.bytes_read,
        stats.reads,
        stats.max_read_bytes,
        stats.cache_live_bytes,
        stats.pinned_bytes,
        stats.pinned_peak_bytes,
        stats.frames,
        stats.metadata_bytes,
        stats.small_weight_bytes
    );
    println!(
        "resident_bytes: metadata_bytes={} small_weight_bytes={} cache_unpinned_bytes={} cache_pinned_bytes={} cache_live_bytes={} pinned_peak_bytes={} peak_resident_bytes={}",
        resident.metadata_bytes,
        resident.small_weight_bytes,
        resident.cache_unpinned_bytes,
        resident.cache_pinned_bytes,
        resident.cache_live_bytes,
        resident.pinned_peak_bytes,
        resident.peak_resident_bytes
    );
    if stats.cache_live_bytes > budget_bytes {
        return Err("cache live bytes exceeded budget".to_string());
    }
    if resident.peak_resident_bytes >= matrix_bytes {
        return Err(format!(
            "provider peak {} bytes is not below matrix bytes {matrix_bytes}",
            resident.peak_resident_bytes
        ));
    }
    drop(provider);
    let io_stats = fs_store.io_stats();
    match io_stats {
        Some(io) => println!(
            "storage_io_stats: requests={} bytes={} read_calls={} max_request_bytes={} cache_hits={} cache_misses={} ns={}",
            io.requests,
            io.bytes,
            io.read_calls,
            io.max_request_bytes,
            io.cache_hits,
            io.cache_misses,
            io.ns
        ),
        None => println!("storage_io_stats: none"),
    }
    Ok(StreamReport {
        shards: shard_paths.len(),
        file_bytes,
        matrices: matrix_count,
        matrix_bytes,
        tiles,
        bytes_verified,
        open_ms,
        stream_ms,
    })
}

const INFER_USAGE: &str = "\
usage:
  paged-bench run --model M [--budget-mib N | --ram-budget-mib N] [--frame-kib N]
                  [--kv f32|f16|q8_0]
                  [--prompt-ids CSV] [--gen N] [--context N] [--workers N]
                  [--backend scalar|aarch64] [--policy lru|mru]
  Runs real Llama or Qwen3.5 inference through PagedWeights
  (Session::prefill_paged / decode_paged). Defaults: budget 4 MiB,
  frame 64 KiB, prompt ids 1,2,3,4, gen 16, greedy sampling, policy mru
  (dense models scan every weight once per token; LRU never hits then).
  --budget-mib bounds the weight frame cache only. --ram-budget-mib bounds the
  whole heap: the frame cache gets what the header estimate leaves over, and
  the run is refused before loading when not even one frame fits; its default
  frame is 1 MiB.";

struct InferOpts {
    model: Option<String>,
    budget_mib: Option<u64>,
    ram_budget_mib: Option<u64>,
    kv: inference_core::KvType,
    frame_kib: Option<usize>,
    prompt_ids: Vec<u32>,
    gen: usize,
    context: Option<usize>,
    workers: Option<usize>,
    backend: Option<String>,
    policy: paged_weights::EvictionPolicy,
    help: bool,
}

fn parse_infer_args(args: &[String]) -> Result<InferOpts, String> {
    let mut o = InferOpts {
        model: None,
        budget_mib: None,
        ram_budget_mib: None,
        kv: inference_core::KvType::F32,
        frame_kib: None,
        prompt_ids: vec![1, 2, 3, 4],
        gen: 16,
        context: None,
        workers: None,
        backend: None,
        policy: paged_weights::EvictionPolicy::Mru,
        help: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        let mut take = |flag: &str| -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match a {
            "-h" | "--help" => o.help = true,
            "--model" | "-m" => o.model = Some(take(a)?),
            "--budget-mib" => {
                let v = take(a)?;
                o.budget_mib = Some(
                    v.parse::<u64>()
                        .map_err(|_| format!("invalid value for {a}: {v}"))?,
                );
            }
            "--ram-budget-mib" => {
                let v = take(a)?;
                o.ram_budget_mib = Some(
                    v.parse::<u64>()
                        .map_err(|_| format!("invalid value for {a}: {v}"))?,
                );
            }
            "--kv" => {
                o.kv = match take(a)?.as_str() {
                    "f32" => inference_core::KvType::F32,
                    "f16" => inference_core::KvType::F16,
                    "q8_0" => inference_core::KvType::Q8_0,
                    v => return Err(format!("invalid value for --kv: {v} (use f32|f16|q8_0)")),
                };
            }
            "--frame-kib" | "--block-kib" => {
                let v = take(a)?;
                o.frame_kib = Some(
                    v.parse::<usize>()
                        .map_err(|_| format!("invalid value for {a}: {v}"))?,
                );
            }
            "--prompt-ids" => {
                let v = take(a)?;
                let mut ids = Vec::new();
                for part in v.split(',') {
                    if part.is_empty() {
                        continue;
                    }
                    ids.push(
                        part.parse::<u32>()
                            .map_err(|_| format!("invalid token id in {a}: {part}"))?,
                    );
                }
                if ids.is_empty() {
                    return Err("--prompt-ids must contain at least one id".to_string());
                }
                o.prompt_ids = ids;
            }
            "--gen" | "-n" => {
                let v = take(a)?;
                o.gen = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid value for {a}: {v}"))?;
            }
            "--context" | "-c" => {
                let v = take(a)?;
                o.context = Some(
                    v.parse::<usize>()
                        .map_err(|_| format!("invalid value for {a}: {v}"))?,
                );
            }
            "--workers" | "-t" => {
                let v = take(a)?;
                o.workers = Some(
                    v.parse::<usize>()
                        .map_err(|_| format!("invalid value for {a}: {v}"))?,
                );
            }
            "--backend" => o.backend = Some(take(a)?),
            "--policy" => {
                o.policy = match take(a)?.as_str() {
                    "lru" => paged_weights::EvictionPolicy::Lru,
                    "mru" => paged_weights::EvictionPolicy::Mru,
                    v => return Err(format!("invalid value for --policy: {v} (use lru|mru)")),
                };
            }
            other => return Err(format!("unknown paged-bench run option: {other}\n{INFER_USAGE}")),
        }
        i += 1;
    }
    Ok(o)
}

fn greedy_token(logits: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > logits[best] {
            best = i;
        }
    }
    best as u32
}

pub fn run_paged_infer_cli(args: &[String]) -> Result<(), String> {
    let o = parse_infer_args(args)?;
    if o.help {
        println!("{INFER_USAGE}");
        return Ok(());
    }
    let model_path = o
        .model
        .as_deref()
        .ok_or_else(|| format!("missing --model M\n{INFER_USAGE}"))?;
    if o.budget_mib == Some(0) || o.ram_budget_mib == Some(0) || o.frame_kib == Some(0) {
        return Err("--budget-mib, --ram-budget-mib and --frame-kib must be >= 1".to_string());
    }
    if o.budget_mib.is_some() && o.ram_budget_mib.is_some() {
        return Err("give --budget-mib or --ram-budget-mib, not both".to_string());
    }
    if o.gen == 0 {
        return Err("--gen must be >= 1".to_string());
    }
    // A total budget holds thousands of small frames, and the cache searches
    // them linearly, so it defaults to 1 MiB tiles.
    let frame_bytes = o
        .frame_kib
        .unwrap_or(if o.ram_budget_mib.is_some() {
            1024
        } else {
            64
        })
        .checked_mul(1024)
        .ok_or_else(|| "--frame-kib overflow".to_string())?;
    let frame_u32 = u32::try_from(frame_bytes)
        .map_err(|_| "--frame-kib exceeds u32::MAX bytes".to_string())?;
    let (root, shard_names, shard_paths) = resolve_shards(model_path)?;
    let needed = o.prompt_ids.len() + o.gen + 1;
    let context_len = o.context.unwrap_or(needed.max(128));
    if needed > context_len {
        return Err(format!(
            "--gen + prompt needs {needed} tokens but --context is {context_len}"
        ));
    }
    let budget_bytes = match o.ram_budget_mib {
        Some(mib) => {
            let (cache, fixed) = crate::admission::paged(
                &root,
                &shard_names,
                context_len,
                o.kv,
                frame_bytes as u64,
                mib.saturating_mul(1024 * 1024),
            )
            .map_err(|e| format!("paged run {e}"))?;
            println!(
                "paged_memory_plan: ram_budget_bytes={} weights_resident={} kv_state={} runtime={} temporary={} frame_cache={cache}",
                mib.saturating_mul(1024 * 1024),
                fixed.weights,
                fixed.kv_cache,
                fixed.runtime_buffers,
                fixed.temporary
            );
            cache
        }
        None => o.budget_mib.unwrap_or(4).saturating_mul(1024 * 1024),
    };
    let mut fs_store = FsFileStore::new(&root);
    let backend_name = o
        .backend
        .clone()
        .unwrap_or_else(|| {
            if cfg!(target_arch = "aarch64") {
                "aarch64".to_string()
            } else {
                "scalar".to_string()
            }
        });
    let scalar = backend_scalar::Scalar;
    let aarch64 = backend_aarch64::Aarch64::new(crate::detect_cpu_features());
    let inner: &dyn compute::Backend = match backend_name.as_str() {
        "scalar" => &scalar,
        "aarch64" => &aarch64,
        other => return Err(format!("unknown backend: {other} (use scalar|aarch64)")),
    };
    let workers = o.workers.unwrap_or_else(crate::default_workers).max(1);
    let pool = crate::ThreadPool::new(workers);

    let t_all = Instant::now();
    let t_open = Instant::now();
    let mut provider = PagedWeights::open(
        Box::new(FileStoreShards::new(&mut fs_store, shard_names)),
        CacheConfig {
            budget_bytes,
            max_frame_bytes: frame_u32,
        },
        &HeaderLimits::default(),
    )
    .map_err(|e| format!("paged open error: {e}"))?;
    provider.set_eviction_policy(o.policy);
    let open_ms = t_open.elapsed().as_secs_f64() * 1e3;
    let t_model = Instant::now();
    let model = inference_core::Model::load_paged(&mut provider)
        .map_err(|e| format!("paged model load error: {e:?}"))?;
    let model_load_ms = t_model.elapsed().as_secs_f64() * 1e3;
    let model_weight_bytes = model.weight_bytes();
    let file_bytes: u64 = provider.header().shard_sizes().iter().copied().sum();
    // --budget-mib bounds the paged weight frame cache only; --ram-budget-mib
    // admitted the session above. The host measures no contiguous free heap
    // extent; Session::new allocates fallibly.
    let mut session = inference_core::Session::new(
        &model,
        inference_core::SessionOptions {
            kv_type: o.kv,
            context_len,
            max_bytes: u64::MAX,
        },
    )
    .map_err(|e| format!("session init error: {e:?}"))?;
    let mut hook = inference_core::NoHook;
    let t_prefill = Instant::now();
    session
        .prefill_paged(
            &o.prompt_ids,
            inner,
            &pool,
            &mut hook,
            &mut provider,
        )
        .map_err(|e| format!("paged prefill error: {e:?}"))?;
    let prefill_ms = t_prefill.elapsed().as_secs_f64() * 1e3;
    let prefill_stats = provider.stats();
    let mut tokens = Vec::with_capacity(o.gen);
    let mut next = greedy_token(session.logits());
    let ttft_ms = t_all.elapsed().as_secs_f64() * 1e3;
    tokens.push(next);
    let mut decode_ns = 0u64;
    let mut decode_steps = 0usize;
    for step in 1..o.gen {
        let t = Instant::now();
        session
            .decode_paged(next, inner, &pool, &mut hook, &mut provider)
            .map_err(|e| format!("paged decode error at step {step}: {e:?}"))?;
        decode_ns = decode_ns.saturating_add(t.elapsed().as_nanos() as u64);
        decode_steps += 1;
        next = greedy_token(session.logits());
        tokens.push(next);
    }
    let decode_ms = decode_ns as f64 / 1e6;
    let decode_tok_s = if decode_ns == 0 {
        0.0
    } else {
        decode_steps as f64 / (decode_ns as f64 / 1e9)
    };
    let prefill_tok_s = if prefill_ms == 0.0 {
        0.0
    } else {
        o.prompt_ids.len() as f64 / (prefill_ms / 1e3)
    };
    let stats = provider.stats();
    let resident = provider.resident_bytes();
    let requests = stats.hits + stats.misses;
    let hit_rate = if requests == 0 {
        0.0
    } else {
        stats.hits as f64 / requests as f64
    };
    let read_amp = if stats.bytes_requested == 0 {
        0.0
    } else {
        stats.bytes_read as f64 / stats.bytes_requested as f64
    };
    let prefill_bytes = prefill_stats.bytes_read;
    let decode_bytes = stats.bytes_read.saturating_sub(prefill_bytes);
    let bytes_per_decode_token = if decode_steps == 0 {
        0.0
    } else {
        decode_bytes as f64 / decode_steps as f64
    };
    let bytes_per_prefill_token = prefill_bytes as f64 / o.prompt_ids.len() as f64;
    println!(
        "paged-run model={model_path} shards={} file_bytes={file_bytes} model_weight_bytes={model_weight_bytes} budget_bytes={budget_bytes} frame_bytes={frame_bytes} workers={} backend={} context_len={context_len} prompt_tokens={} gen={}",
        shard_paths.len(),
        pool.workers(),
        backend_name,
        o.prompt_ids.len(),
        o.gen
    );
    println!("tokens={tokens:?}");
    println!("eviction_policy={:?}", o.policy);
    println!(
        "timings_ms: open={open_ms:.3} model_load={model_load_ms:.3} prefill={prefill_ms:.3} ttft={ttft_ms:.3} decode_total={decode_ms:.3} decode_per_token={:.3} prefill_tok_s={prefill_tok_s:.2} decode_tok_s={decode_tok_s:.2}",
        if decode_steps == 0 {
            0.0
        } else {
            decode_ms / decode_steps as f64
        }
    );
    println!(
        "storage: prefill_bytes={prefill_bytes} decode_bytes={decode_bytes} bytes_per_prefill_token={bytes_per_prefill_token:.0} bytes_per_decode_token={bytes_per_decode_token:.0} total_bytes_read={} bytes_requested={} reads={} read_amplification={read_amp:.4}",
        stats.bytes_read, stats.bytes_requested, stats.reads
    );
    println!(
        "cache: hits={} misses={} hit_rate={hit_rate:.6} evictions={} max_read_bytes={} frames={} cache_live_bytes={} pinned_bytes={} pinned_peak_bytes={}",
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.max_read_bytes,
        stats.frames,
        stats.cache_live_bytes,
        stats.pinned_bytes,
        stats.pinned_peak_bytes
    );
    println!(
        "resident_bytes: metadata_bytes={} small_weight_bytes={} cache_unpinned_bytes={} cache_pinned_bytes={} cache_live_bytes={} pinned_peak_bytes={} peak_resident_bytes={}",
        resident.metadata_bytes,
        resident.small_weight_bytes,
        resident.cache_unpinned_bytes,
        resident.cache_pinned_bytes,
        resident.cache_live_bytes,
        resident.pinned_peak_bytes,
        resident.peak_resident_bytes
    );
    if stats.pinned_bytes != 0 {
        return Err("pinned bytes leaked after paged run".to_string());
    }
    if resident.peak_resident_bytes >= model_weight_bytes {
        return Err(format!(
            "provider peak {} bytes is not below model weight bytes {model_weight_bytes}",
            resident.peak_resident_bytes
        ));
    }
    drop(session);
    drop(model);
    drop(provider);
    let io_stats = fs_store.io_stats();
    match io_stats {
        Some(io) => println!(
            "storage_io_stats: requests={} bytes={} read_calls={} max_request_bytes={} cache_hits={} cache_misses={} ns={}",
            io.requests,
            io.bytes,
            io.read_calls,
            io.max_request_bytes,
            io.cache_hits,
            io.cache_misses,
            io.ns
        ),
        None => println!("storage_io_stats: none"),
    }
    Ok(())
}

pub fn run_paged_stream_cli(args: &[String]) -> Result<(), String> {
    let opts = stream_parse_args(args)?;
    if opts.help {
        println!("{STREAM_USAGE}");
        return Ok(());
    }
    let report = stream_model(&opts)?;
    println!(
        "paged_bench_summary: shards={} file_bytes={} matrices={} matrix_bytes={} row_ranges={} bytes_verified={} open_ms={:.3} stream_ms={:.3}",
        report.shards,
        report.file_bytes,
        report.matrices,
        report.matrix_bytes,
        report.tiles,
        report.bytes_verified,
        report.open_ms,
        report.stream_ms
    );
    Ok(())
}
