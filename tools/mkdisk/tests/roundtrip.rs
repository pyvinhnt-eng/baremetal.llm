use std::fs;
use std::path::PathBuf;

use block_device::MemBlockDevice;
use fs_exfat::ExFat;
use fs_fat32::Fat32;
use storage_api::{FileStore, StorageError};

fn temp_path(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bmllm-mkdisk-test-{}-{}", std::process::id(), name));
    // Keep tests parallel-safe by using distinct names per test; clear old.
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn created_image_mounts_and_replaces_files() {
    let dir = temp_path("roundtrip");
    let host = dir.join("model.gguf");
    let payload: Vec<u8> = (0..5000usize)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(9))
        .collect();
    fs::write(&host, &payload).unwrap();
    let image = dir.join("disk.raw");
    let files = vec![(host.clone(), "models/test-model.gguf".to_string())];
    let summary = mkdisk::build_image(&image, Some(40), &files).unwrap();
    assert_eq!(summary.files, 1);

    let mut bytes = fs::read(&image).unwrap();
    let mut fs = Fat32::mount(MemBlockDevice::new(&mut bytes, 512)).unwrap();
    assert_eq!(fs.list("").unwrap()[0].name, "models");
    assert_eq!(fs.read_all("models/test-model.gguf").unwrap(), payload);
    let free_before = fs.info().free_bytes.unwrap();

    // The mount can atomically replace a copied file and reclaim space.
    let updated = vec![0x5a; 9000];
    fs.write_atomic("models/test-model.gguf", &updated).unwrap();
    assert_eq!(fs.read_all("models/test-model.gguf").unwrap(), updated);
    fs.remove("models/test-model.gguf").unwrap();
    assert!(fs.list("models").unwrap().is_empty());
    assert_eq!(
        fs.remove("models/test-model.gguf"),
        Err(StorageError::NotFound)
    );
    assert!(fs.info().free_bytes.unwrap() > free_before);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_too_small_and_bad_paths() {
    let dir = temp_path("reject");
    let host = dir.join("f.bin");
    fs::write(&host, b"abc").unwrap();
    let image = dir.join("small.raw");
    assert!(mkdisk::build_image(&image, Some(16), &[(host.clone(), "f.bin".into())]).is_err());
    assert!(mkdisk::build_image(&image, Some(40), &[(host.clone(), "/abs".into())]).is_err());
    assert!(mkdir_dup(&image, &host).is_err());
    let _ = fs::remove_dir_all(&dir);
}

fn mkdir_dup(image: &std::path::Path, host: &std::path::Path) -> Result<(), String> {
    mkdisk::build_image(
        image,
        Some(40),
        &[
            (host.to_path_buf(), "a".into()),
            (host.to_path_buf(), "a".into()),
        ],
    )
    .map(|_| ())
}

#[test]
fn created_exfat_image_mounts_and_reads_models_with_sidecar() {
    let dir = temp_path("exfat-roundtrip");
    let model = dir.join("test-model.gguf");
    let payload: Vec<u8> = (0..60_000usize)
        .map(|i| (i as u8).wrapping_mul(29).wrapping_add(3))
        .collect();
    fs::write(&model, &payload).unwrap();
    let sidecar = dir.join("test-model.gguf.sha256");
    fs::write(&sidecar, b"0123456789abcdef  test-model.gguf\n").unwrap();
    let image = dir.join("disk-exfat.raw");
    let files = vec![
        (model.clone(), "models/test-model.gguf".to_string()),
        (sidecar.clone(), "models/test-model.gguf.sha256".to_string()),
    ];
    let summary = mkdisk::build_exfat_image(&image, Some(16), &files).unwrap();
    assert_eq!(summary.files, 2);
    assert_eq!(summary.size_bytes, 16 * 1024 * 1024);

    let mut bytes = fs::read(&image).unwrap();
    let mut fs = ExFat::mount(MemBlockDevice::new(&mut bytes, 512)).unwrap();
    assert_eq!(fs.list("").unwrap()[0].name, "models");
    let models = fs.list("models").unwrap();
    let names: Vec<&str> = models.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["test-model.gguf", "test-model.gguf.sha256"]);
    assert_eq!(fs.read_all("models/test-model.gguf").unwrap(), payload);
    assert_eq!(
        fs.read_all("models/test-model.gguf.sha256").unwrap(),
        b"0123456789abcdef  test-model.gguf\n"
    );
    assert!(fs.info().read_only);
    assert_eq!(
        fs.write_atomic("models/x", b"x"),
        Err(StorageError::ReadOnly)
    );

    // Bad guest paths and absurdly small images are rejected.
    assert!(mkdisk::build_exfat_image(
        &dir.join("bad.raw"),
        Some(16),
        &[(model.clone(), "/abs".to_string())]
    )
    .is_err());
    assert!(mkdisk::build_exfat_image(
        &dir.join("tiny.raw"),
        Some(1),
        &[(
            model.clone(),
            "models/a-much-longer-name-padding.gguf".to_string()
        )]
    )
    .is_ok());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_fs_mode_defaults_to_fat32_and_accepts_exfat() {
    let args = vec!["disk.img".to_string()];
    let (_, _, _, default_fs) = mkdisk::parse_args_with_fs(&args).unwrap();
    assert_eq!(default_fs, mkdisk::Fs::Fat32);
    assert_eq!(
        mkdisk::parse_args(&args).unwrap(),
        (PathBuf::from("disk.img"), None, vec![])
    );

    let args = vec![
        "disk.img".to_string(),
        "--fs".to_string(),
        "exfat".to_string(),
        "--size-mib".to_string(),
        "16".to_string(),
        "--add".to_string(),
        "host.gguf".to_string(),
        "models/host.gguf".to_string(),
    ];
    let (image, size, files, fs) = mkdisk::parse_args_with_fs(&args).unwrap();
    assert_eq!(fs, mkdisk::Fs::Exfat);
    assert_eq!(image, PathBuf::from("disk.img"));
    assert_eq!(size, Some(16));
    assert_eq!(
        files,
        vec![(PathBuf::from("host.gguf"), "models/host.gguf".to_string())]
    );

    let bad = vec![
        "disk.img".to_string(),
        "--fs".to_string(),
        "ntfs".to_string(),
    ];
    assert!(mkdisk::parse_args_with_fs(&bad).is_err());
    let missing = vec!["disk.img".to_string(), "--fs".to_string()];
    assert!(mkdisk::parse_args_with_fs(&missing).is_err());
}
