mod support;

use model_store::{
    inspect_bytes, inspect_file, load_verified_file, load_verified_file_with_policy, verify_file,
    InspectLimits, Integrity, IntegrityPolicy, MemoryBudget, ModelCatalog, ModelError,
};
use std::path::PathBuf;
use support::MemFileStore;

fn model_path(name: &str) -> PathBuf {
    std::env::var_os("BMLLM_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"))
        .join(name)
}

#[test]
fn discovers_and_inspects_real_headers_without_reading_weights() {
    let mut store = MemFileStore::new();
    for name in ["smollm2-135m-q4_0.gguf", "stories260K-q4_0.gguf"] {
        let path = model_path(name);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                assert!(std::env::var_os("BMLLM_TEST_MODELS").is_none(), "{path:?}");
                if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
                    panic!("missing GGUF fixture for catalog test: {path:?}");
                }
                eprintln!("skipping missing GGUF fixture {path:?}");
                return;
            }
            Err(e) => panic!("reading {path:?}: {e}"),
        };
        let info = inspect_bytes(&bytes, &InspectLimits::default()).unwrap();
        store.insert(&format!("models/{name}"), bytes);
        store.reset_counters();
        store.read_limit = Some(11);
        let file_info = inspect_file(
            &mut store,
            &format!("models/{name}"),
            &InspectLimits {
                chunk: 17,
                ..InspectLimits::default()
            },
        )
        .unwrap();
        assert_eq!(file_info, info);
        assert_eq!(info.arch.as_deref(), Some("llama"));
        assert_eq!(info.quant, "Q4_0");
        assert!(info.params > 100_000 && info.context_len.is_some() && info.tokenizer.is_some());
        assert!(store.max_read <= 17);
        assert!(store.max_end <= info.data_offset);
        assert!(store.bytes_read < info.file_size / 20);
        eprintln!(
            "{name}: {} params, {} bytes read of {}, first weight at {}",
            info.params, store.bytes_read, info.file_size, info.data_offset
        );
    }
    store.insert("models/nested/skipped.gguf", vec![]);
    store.insert("models/skipped.txt", vec![]);
    store.reset_counters();
    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 2);
    assert_eq!(catalog.discover(&mut store).unwrap(), 2);
    assert_eq!(catalog.entries().len(), 2);
    assert_eq!(store.read_calls, 0);
    assert_eq!(catalog.find("models/stories260K-q4_0.gguf").unwrap().id, 1);
}

#[test]
fn streaming_verification_and_budgeted_load_handle_short_reads() {
    let mut store = MemFileStore::new();
    store.read_limit = Some(2);
    let path = "models/example.gguf";
    let sidecar = "models/example.gguf.sha256";
    let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    store.insert(path, b"abc".to_vec());
    assert_eq!(
        verify_file(&mut store, path).unwrap(),
        Integrity::Unverified { sha256: sha.into() }
    );
    store.insert(
        sidecar,
        format!("{}  example.gguf\n", sha.to_ascii_uppercase()).into_bytes(),
    );
    assert_eq!(
        verify_file(&mut store, path).unwrap(),
        Integrity::Verified { sha256: sha.into() }
    );
    let (loaded, integrity) =
        load_verified_file(&mut store, path, MemoryBudget::new(64, 30)).unwrap();
    assert_eq!(loaded.bytes(), b"abc");
    assert_eq!(loaded.bytes().as_ptr().align_offset(32), 0);
    assert_eq!(integrity, Integrity::Verified { sha256: sha.into() });
    assert_eq!(
        load_verified_file(&mut store, path, MemoryBudget::new(64, 31)).unwrap_err(),
        ModelError::OutOfBudget {
            needed: 34,
            available: 64,
            reserve: 31
        }
    );
    store.insert(path, b"abd".to_vec());
    assert!(matches!(
        verify_file(&mut store, path),
        Ok(Integrity::Mismatch { .. })
    ));
    assert!(matches!(
        load_verified_file(&mut store, path, MemoryBudget::new(64, 0)),
        Err(ModelError::ChecksumMismatch { .. })
    ));
    store.insert(sidecar, b"bad".to_vec());
    assert_eq!(verify_file(&mut store, path), Err(ModelError::BadSidecar));
}

#[test]
fn missing_sidecar_is_refused_when_integrity_is_required() {
    let mut store = MemFileStore::new();
    let path = "models/no-sidecar.gguf";
    let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    store.insert(path, b"abc".to_vec());
    assert!(matches!(
        load_verified_file_with_policy(
            &mut store,
            path,
            MemoryBudget::new(64, 0),
            IntegrityPolicy::RequireSidecar,
        ),
        Err(ModelError::Unverified)
    ));
    let (loaded, integrity) = load_verified_file_with_policy(
        &mut store,
        path,
        MemoryBudget::new(64, 0),
        IntegrityPolicy::AllowUnverified,
    )
    .unwrap();
    assert_eq!(loaded.bytes(), b"abc");
    assert_eq!(integrity, Integrity::Unverified { sha256: sha.into() });
    // Library default remains permissive so host tools can report unverified.
    let (_, integrity) = load_verified_file(&mut store, path, MemoryBudget::new(64, 0)).unwrap();
    assert_eq!(integrity, Integrity::Unverified { sha256: sha.into() });
    // A malformed sidecar is refused under either policy.
    store.insert("models/no-sidecar.gguf.sha256", b"not a digest".to_vec());
    assert!(matches!(
        load_verified_file_with_policy(
            &mut store,
            path,
            MemoryBudget::new(64, 0),
            IntegrityPolicy::AllowUnverified,
        ),
        Err(ModelError::BadSidecar)
    ));
}

#[test]
fn malformed_or_unreadable_headers_return_errors() {
    let limits = InspectLimits::default();
    assert_eq!(inspect_bytes(b"xyz", &limits), Err(ModelError::Truncated));
    assert_eq!(inspect_bytes(b"xyz!", &limits), Err(ModelError::BadMagic));
    let mut store = MemFileStore::new();
    let path = "models/bad.gguf";
    store.insert(path, b"GGUF".to_vec());
    store.read_limit = Some(0);
    assert_eq!(
        inspect_file(&mut store, path, &limits),
        Err(ModelError::Truncated)
    );
    assert_eq!(verify_file(&mut store, path), Err(ModelError::Truncated));
}
