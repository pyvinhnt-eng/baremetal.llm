mod support;

use backend_scalar::Scalar;
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits, LlamaConfig};
use model_store::{
    load_split_file, load_split_file_with_config, load_split_verified_file_with_policy,
    split_fingerprint, InspectLimits, Integrity, IntegrityPolicy, LoadConfig, MemoryBudget,
    ModelCatalog, ModelError, ModelIdentity,
};
use platform_api::InlinePool;
use std::vec::Vec;
use support::MemFileStore;

use support::{split_gguf_bytes, synthetic_model};

fn sha256_of(bytes: &[u8]) -> String {
    match model_store::verify_bytes(bytes, None).unwrap() {
        Integrity::Unverified { sha256 } | Integrity::Verified { sha256 } => sha256,
        other => panic!("unexpected {other:?}"),
    }
}

fn insert_sidecars(store: &mut MemFileStore, paths: &[String]) {
    for path in paths {
        let sha = sha256_of(store.get(path).unwrap());
        store.insert(
            &format!("{path}.sha256"),
            format!("{sha}  shard\n").into_bytes(),
        );
    }
}

fn greedy_tokens(gguf: &Gguf<'_>, prompt: &[u32], steps: usize) -> Vec<u32> {
    let model = Model::load(gguf).unwrap();
    let context_len = model.config.max_seq_len.min(32);
    let mut session = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();
    session
        .prefill(prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
    let mut out = Vec::new();
    for i in 0..steps {
        let token = sampler.sample(session.logits());
        out.push(token);
        if i + 1 < steps {
            session
                .decode(token, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
        }
    }
    out
}

fn shard_paths(base: &str, count: usize) -> Vec<String> {
    (1..=count)
        .map(|i| format!("models/{base}-{i:05}-of-{count:05}.gguf"))
        .collect()
}

#[test]
fn split_three_shards_token_parity_discovery_and_bounded_loads() {
    let full = synthetic_model();
    let shards = split_gguf_bytes(&full, 3);
    let paths = shard_paths("synth", 3);
    let mut store = MemFileStore::new();
    let mut total_size = 0u64;
    for (path, bytes) in paths.iter().zip(&shards) {
        total_size += bytes.len() as u64;
        store.insert(path, bytes.clone());
    }

    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    let entry = &catalog.entries()[0];
    assert_eq!(entry.name, "synth");
    assert_eq!(entry.shard_count, 3);
    assert_eq!(entry.size, total_size);
    assert_eq!(entry.split_error, None);
    assert_eq!(entry.shards, paths);
    assert!(matches!(
        &entry.source,
        model_store::ModelSource::File { path } if *path == paths[0]
    ));

    let info = catalog
        .inspect(entry.id, Some(&mut store), &InspectLimits::default())
        .unwrap();
    assert_eq!(info.shard_count, 3);
    assert_eq!(info.file_size, total_size);
    assert_eq!(
        info.tensor_count,
        Gguf::parse(&full, &Limits::default())
            .unwrap()
            .tensors()
            .len() as u64
    );
    assert_eq!(info.arch.as_deref(), Some("llama"));

    // Loading through the catalogue gives each shard its own aligned buffer
    // and a multi-shard Gguf view whose metadata comes from shard 0.
    let (loaded, integrities) = catalog
        .load_shards(
            entry.id,
            &mut store,
            MemoryBudget::new(total_size + 1024, 0),
        )
        .unwrap();
    assert!(integrities.is_some());
    assert_eq!(loaded.len(), 3);
    assert_eq!(loaded.total_len(), total_size);
    for (i, shard) in loaded.shards().iter().enumerate() {
        assert_eq!(shard.bytes().as_ptr().align_offset(32), 0);
        assert_eq!(shard.bytes(), shards[i].as_slice());
    }
    let gguf = loaded.parse_gguf(&Limits::default()).unwrap();
    let full_gguf = Gguf::parse(&full, &Limits::default()).unwrap();
    assert_eq!(gguf.tensors().len(), full_gguf.tensors().len());
    assert_eq!(
        LlamaConfig::from_gguf(&gguf).unwrap(),
        LlamaConfig::from_gguf(&full_gguf).unwrap()
    );
    let mut seen_shards = [false; 3];
    for t in gguf.tensors() {
        seen_shards[t.shard as usize] = true;
        let original = full_gguf.tensor(t.name).unwrap();
        assert_eq!(t.data, original.data, "tensor {} differs", t.name);
        assert_eq!(gguf.tensor_location(t.name), Some((t.shard, t.offset)));
    }
    assert_eq!(seen_shards, [true; 3]);

    let prompt = [1u32, 2, 3, 4];
    let expected = greedy_tokens(&full_gguf, &prompt, 16);
    let actual = greedy_tokens(&gguf, &prompt, 16);
    assert_eq!(actual, expected, "split greedy tokens differ from unsplit");

    // Same 1-shard path helper (for a single-file model path unchanged).
    let single_store_load = load_split_file(
        &mut store,
        &paths[..1],
        MemoryBudget::new(total_size + 1024, 0),
    );
    // A lone shard of a 3-shard set must be rejected, not silently accepted.
    assert!(single_store_load.is_err());

    // Bounded reads with a small configurable read-ahead over short reads.
    let mut bounded = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        bounded.insert(path, bytes.clone());
    }
    bounded.read_limit = Some(7);
    bounded.reset_counters();
    let config = LoadConfig::new(64);
    let loaded = load_split_file_with_config(
        &mut bounded,
        &paths,
        MemoryBudget::new(total_size + 1024, 0),
        &config,
    )
    .unwrap();
    assert_eq!(loaded.len(), 3);
    for (i, shard) in loaded.shards().iter().enumerate() {
        assert_eq!(shard.bytes(), shards[i].as_slice());
    }
    assert!(bounded.max_read <= 64, "max read {}", bounded.max_read);
    assert!(bounded.read_calls > 3);
    assert!(bounded.bytes_read >= total_size);
    assert!(bounded.max_end <= total_size);

    // Tight budget rejects with the summed shard requirement.
    let needed: u64 = shards.iter().map(|s| s.len() as u64 + 31).sum();
    assert_eq!(
        load_split_file(&mut store, &paths, MemoryBudget::new(needed, 1),).unwrap_err(),
        ModelError::OutOfBudget {
            needed,
            available: needed,
            reserve: 1
        }
    );
}

#[test]
fn missing_and_corrupt_shards_are_rejected() {
    let full = synthetic_model();
    let shards = split_gguf_bytes(&full, 3);
    let paths = shard_paths("broken", 3);

    // Missing middle shard: catalogue groups present files, flags missing_shard,
    // and both inspect and load refuse.
    let mut store = MemFileStore::new();
    store.insert(&paths[0], shards[0].clone());
    store.insert(&paths[2], shards[2].clone());
    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    let entry = &catalog.entries()[0];
    assert_eq!(entry.shard_count, 3);
    assert_eq!(entry.split_error, Some("missing_shard"));
    assert!(matches!(
        &entry.source,
        model_store::ModelSource::File { path } if *path == paths[0]
    ));
    assert_eq!(
        catalog.inspect(0, Some(&mut store), &InspectLimits::default()),
        Err(ModelError::Split("missing_shard"))
    );
    assert_eq!(
        catalog
            .load_shards(0, &mut store, MemoryBudget::new(1 << 20, 0))
            .unwrap_err(),
        ModelError::Split("missing_shard")
    );
    // Direct loader with an absent shard path also refuses.
    let mut missing = MemFileStore::new();
    missing.insert(&paths[0], shards[0].clone());
    missing.insert(&paths[1], shards[1].clone());
    assert_eq!(
        load_split_file(&mut missing, &paths, MemoryBudget::new(1 << 20, 0)).unwrap_err(),
        ModelError::Split("missing_shard")
    );

    // Corrupt header magic on shard 2 after discovery.
    let mut bad_header = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        bad_header.insert(path, bytes.clone());
    }
    bad_header.get_mut(&paths[1]).unwrap()[0] = b'X';
    let mut cat = ModelCatalog::new();
    assert_eq!(cat.discover(&mut bad_header).unwrap(), 1);
    assert_eq!(cat.entries()[0].split_error, Some("invalid_shard_header"));
    assert!(load_split_file(&mut bad_header, &paths, MemoryBudget::new(1 << 20, 0)).is_err());

    // Truncated shard: valid header, corrupt/short tensor payload.
    let mut truncated_store = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        truncated_store.insert(path, bytes.clone());
    }
    truncated_store.get_mut(&paths[2]).unwrap().pop();
    truncated_store.get_mut(&paths[2]).unwrap().pop();
    assert!(load_split_file(&mut truncated_store, &paths, MemoryBudget::new(1 << 20, 0)).is_err());

    // Per-shard sidecars: valid passes, payload corruption is a checksum error.
    let mut verified = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        verified.insert(path, bytes.clone());
    }
    insert_sidecars(&mut verified, &paths);
    let (loaded, integrities) = load_split_verified_file_with_policy(
        &mut verified,
        &paths,
        MemoryBudget::new(1 << 20, 0),
        IntegrityPolicy::RequireSidecar,
    )
    .unwrap();
    assert_eq!(loaded.len(), 3);
    assert!(integrities
        .iter()
        .all(|i| matches!(i, Integrity::Verified { .. })));
    let last = verified.get_mut(&paths[2]).unwrap();
    let n = last.len();
    last[n - 1] ^= 0xFF;
    assert!(matches!(
        load_split_verified_file_with_policy(
            &mut verified,
            &paths,
            MemoryBudget::new(1 << 20, 0),
            IntegrityPolicy::RequireSidecar,
        ),
        Err(ModelError::ChecksumMismatch { .. })
    ));
    // Without sidecars and RequireSidecar, split verification refuses before loading.
    let mut no_sidecar = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        no_sidecar.insert(path, bytes.clone());
    }
    assert_eq!(
        load_split_verified_file_with_policy(
            &mut no_sidecar,
            &paths,
            MemoryBudget::new(1 << 20, 0),
            IntegrityPolicy::RequireSidecar,
        )
        .unwrap_err(),
        ModelError::Unverified
    );
}

#[test]
fn plain_gguf_with_shard_style_name_is_rejected() {
    let full = synthetic_model();
    let mut store = MemFileStore::new();
    for name in [
        "models/plain-00002-of-00003.gguf",
        "models/plain-00001-of-00003.gguf",
        "models/plain-00002-of-00002.gguf",
    ] {
        store.insert(name, full.clone());
        assert_eq!(
            load_split_file(
                &mut store,
                &[name.to_string()],
                MemoryBudget::new(1 << 20, 0)
            )
            .unwrap_err(),
            ModelError::Split("shard_count_mismatch"),
            "{name}"
        );
    }
    // The 1-of-1 shard-style name is consistent with a plain single model.
    let ok = "models/plain-00001-of-00001.gguf";
    store.insert(ok, full.clone());
    let loaded =
        load_split_file(&mut store, &[ok.to_string()], MemoryBudget::new(1 << 20, 0)).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.shard(0).unwrap().bytes(), full.as_slice());
}

#[test]
fn split_verify_sha256_aggregates_every_shard() {
    let full = synthetic_model();
    let shards = split_gguf_bytes(&full, 3);
    let paths = shard_paths("verify", 3);
    let insert_shards = |store: &mut MemFileStore| {
        for (path, bytes) in paths.iter().zip(&shards) {
            store.insert(path, bytes.clone());
        }
    };

    // Aggregate fingerprint identity over every shard's index, size and
    // actual digest; integrity status stays a separate value.
    let digests: Vec<String> = shards.iter().map(|bytes| sha256_of(bytes)).collect();
    let triples: Vec<(u32, u64, &str)> = shards
        .iter()
        .enumerate()
        .map(|(i, bytes)| (i as u32 + 1, bytes.len() as u64, digests[i].as_str()))
        .collect();
    let expected_fingerprint = split_fingerprint(&triples).unwrap();
    let expected_identity = ModelIdentity::Split {
        fingerprint: expected_fingerprint.clone(),
        shards: 3,
    };
    assert_eq!(expected_identity.as_str(), expected_fingerprint);

    // Shard 0 verified; shards 1 and 2 have no sidecar -> aggregate is
    // Unverified (never Verified from the first shard alone).
    let mut store = MemFileStore::new();
    insert_shards(&mut store);
    let shard0_sidecar = format!("{}  shard\n", sha256_of(&shards[0]));
    store.insert(&format!("{}.sha256", paths[0]), shard0_sidecar.into_bytes());
    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    let id = catalog.entries()[0].id;
    assert_eq!(
        catalog.verify_sha256(id, Some(&mut store)).unwrap(),
        Integrity::Unverified {
            sha256: sha256_of(&shards[1])
        }
    );
    let (identity, integrity) = catalog
        .verify_identity_sha256(id, Some(&mut store))
        .unwrap();
    assert_eq!(identity, expected_identity);
    assert_eq!(identity.as_str(), expected_fingerprint);
    assert_eq!(
        integrity,
        Integrity::Unverified {
            sha256: digests[1].clone()
        }
    );
    let per_shard = catalog.verify_split_sha256(id, &mut store).unwrap();
    assert_eq!(per_shard.len(), 3);
    assert!(matches!(per_shard[0], Integrity::Verified { .. }));
    assert!(matches!(per_shard[1], Integrity::Unverified { .. }));
    assert!(matches!(per_shard[2], Integrity::Unverified { .. }));

    // All sidecars matching -> aggregate is Verified.
    insert_sidecars(&mut store, &paths);
    assert_eq!(
        catalog.verify_sha256(id, Some(&mut store)).unwrap(),
        Integrity::Verified {
            sha256: sha256_of(&shards[0])
        }
    );
    let (identity, integrity) = catalog
        .verify_identity_sha256(id, Some(&mut store))
        .unwrap();
    assert_eq!(identity, expected_identity);
    assert_eq!(
        integrity,
        Integrity::Verified {
            sha256: sha256_of(&shards[0])
        }
    );

    // Mismatch in a later shard outranks Verified/Unverified on earlier shards,
    // and every shard is still checked.
    let mut mismatched = MemFileStore::new();
    insert_shards(&mut mismatched);
    let bad = "0".repeat(64);
    mismatched.insert(
        &format!("{}.sha256", paths[1]),
        format!("{bad}  shard\n").into_bytes(),
    );
    mismatched.insert(
        &format!("{}.sha256", paths[2]),
        format!("{}  shard\n", sha256_of(&shards[2])).into_bytes(),
    );
    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut mismatched).unwrap(), 1);
    let id = catalog.entries()[0].id;
    assert_eq!(
        catalog.verify_sha256(id, Some(&mut mismatched)).unwrap(),
        Integrity::Mismatch {
            expected: bad.clone(),
            actual: sha256_of(&shards[1]),
        }
    );
    let (identity, integrity) = catalog
        .verify_identity_sha256(id, Some(&mut mismatched))
        .unwrap();
    assert_eq!(identity, expected_identity);
    assert_eq!(
        integrity,
        Integrity::Mismatch {
            expected: bad,
            actual: sha256_of(&shards[1]),
        }
    );
}

#[test]
fn unrepresentable_shard_paths_flag_split_error() {
    // Non-ASCII shard names are listed by a FileStore but fail the frozen
    // storage-api path contract; discovery must flag the group, never expose
    // a silently truncated shard list.
    let paths: Vec<String> = (1..=3)
        .map(|i| format!("models/模型-{i:05}-of-{count:05}.gguf", count = 3))
        .collect();
    let mut store = MemFileStore::new();
    for path in &paths {
        store.insert(path, vec![0u8; 16]);
    }
    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    let entry = &catalog.entries()[0];
    assert_eq!(entry.name, "模型");
    assert_eq!(entry.shard_count, 3);
    assert_eq!(entry.split_error, Some("bad_shard_path"));
    assert_eq!(
        catalog.inspect(entry.id, Some(&mut store), &InspectLimits::default()),
        Err(ModelError::Split("bad_shard_path"))
    );
    assert_eq!(
        catalog
            .load_shards(entry.id, &mut store, MemoryBudget::new(1 << 20, 0))
            .unwrap_err(),
        ModelError::Split("bad_shard_path")
    );
}

#[test]
fn real_smollm2_split_if_present() {
    let model_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/smollm2-135m-instruct-q4_0.gguf");
    let Ok(bytes) = std::fs::read(&model_path) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing model for real split test: {}",
                model_path.display()
            );
        }
        eprintln!(
            "skipping real split test: {} not present",
            model_path.display()
        );
        return;
    };
    let shards = split_gguf_bytes(&bytes, 2);
    let paths = shard_paths("smollm2-split", 2);
    let mut store = MemFileStore::new();
    let mut total = 0u64;
    for (p, b) in paths.iter().zip(&shards) {
        total += b.len() as u64;
        store.insert(p, b.clone());
    }
    let mut catalog = ModelCatalog::new();
    catalog.discover(&mut store).unwrap();
    let (loaded, _) = catalog
        .load_shards(0, &mut store, MemoryBudget::new(total + 4096, 0))
        .unwrap();
    let split_gguf = loaded.parse_gguf(&Limits::default()).unwrap();
    let full = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let prompt = [1u32, 2, 3, 4];
    assert_eq!(
        greedy_tokens(&split_gguf, &prompt, 16),
        greedy_tokens(&full, &prompt, 16)
    );
}
