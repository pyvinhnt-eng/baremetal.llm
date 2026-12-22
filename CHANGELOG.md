# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
for its pre-release version tags. Evidence status words follow
[`docs/STATUS.md`](docs/STATUS.md): PHYSICAL VERIFIED, EMULATED, HOST TESTED,
BLOCKED and NOT TESTED. This snapshot summarises what exists now, not every
development phase.

## [0.1.0-alpha.1] - unreleased

Developer-preview release candidate. Nothing is published, pushed or deployed
to a phone without the owner's separate approval.

### Added

- Shared Rust inference engine: `no_std` core crates with a portable scalar
  backend and an AArch64 NEON / dot-product / FP16 backend; quantized
  kernels are tested bit-identical to the scalar reference, and F32/F16 and
  other floating-point kernels match it within documented tolerances.
- GGUF model parsing, SentencePiece and GPT-2 byte-level BPE tokenizers,
  Llama-family decoders (including Qwen3.5 hybrid DeltaNet + attention,
  thinking mode and Granite MoE), sampling, KV-cache options, recurrent-state
  checkpoints, paged weights and MTP (hosted, default-off).
- Four platforms over the same core: hosted command-line tool `bmllm`
  (`info`, `tokenize`, `run`, `bench`, `models`, `data`), the Android
  Jetpack Compose app through JNI, the freestanding bare-metal kernel for
  the Xiaomi POCO F3 (`alioth`), and the QEMU `virt` machine.
- Bare-metal kernel with EL2-to-EL1 entry, MMU, heap, GICv3, timer, PL011
  console, PSCI SMP worker pool, framebuffer TUI, USB CDC-ACM serial console,
  FAT32/virtio-blk model loading under QEMU, read-only TSENS thermal and EPSS
  frequency controls, and fail-closed thermal guard wiring.
- TUI chat, benchmark and system screens on bare metal and Android; benchmark
  records with schema-v2 provenance and `benchcmp` comparison tooling.
- Model fetch and verification scripts with pinned revisions and SHA-256
  checks (`tools/models/`); models are downloaded, not distributed.
- Android release engineering: separated dev and production signing, local
  dev key under `~/.bmllm-android/`, dev-signed APK naming, checksums and
  certificate-digest verification; Gradle `minSdk` 26, `targetSdk` 36,
  `compileSdk` 36.
- Deployment safety guards for the alioth path: explicit serial selection
  (`--serial` or `ANDROID_SERIAL`), Android/fastboot identity checks, boot
  image magic checks, image manifests with SHA-256 and platform, embedded
  variant marker, and destructive-command guards.
- Privacy and repository security tooling: `tools/security/scan-repo.sh`
  with project rules and allowlist, `tools/security/sanitize-evidence.py`
  (stable serial aliases and path placeholders, idempotent, JSON-preserving)
  with tests.
- Optional OpenUnifiedNPU (OUNPU) integration workspaces kept out of the
  default build: OUNPU CPU backend and a Vulkan test program on Android
  (PHYSICAL VERIFIED as a test program, slower than the native CPU engine,
  not in the APK); Hexagon HVX transport code is HOST TESTED with mocks only.
- Documentation for architecture, kernel, inference, kernels, thermal safety,
  Android, deployment, recovery, hardware capability matrices, provenance
  and per-phase reports.

### Changed

- Phase 22 CPU work: prefill improved 1.30x to 1.39x (bare metal) and 1.30x
  to 1.36x (Android) over Phase 21 at 512 tokens with the same tokens
  (PHYSICAL VERIFIED); a 30-minute run passed. llama.cpp still has faster
  prefill on the phone. After a later K-quant change, Qwen3.5 replies were
  measured at 35.7 tok/s against llama.cpp's 33.5.
- Benchmark methodology now labels evidence classes and keeps raw records
  with provenance; cross-session numbers are not compared directly.

### Security

- Repository privacy audit (Phase 23A): tracked evidence sanitized, scan
  rules for serials, personal paths, e-mail addresses, private keys and
  keystore literals; publication strategy documented with no history rewrite.
- Untrusted-input hardening for GGUF parsing, tokenizers, file systems and
  JNI inputs; `unsafe` inventory and independent audits (reports not published).
- No security certification is claimed.
- Release-candidate review (Phase 23.1): fixed an out-of-bounds NEON
  `matmul` access reachable through wrapped length arithmetic, enforced the
  Android session thread-safety invariants at compile time, replaced raw JNI
  handles with generation-checked tables, bounded model layer counts found by
  fuzzing, redacted phone identifiers from a boot photo and a serial log,
  added device-identity and image checks to `tools/alioth-dump.py`, gated
  release signing secrets behind a GitHub environment, and added full
  third-party licence texts to the shipped notices. 

### Known limitations

- Bare-metal touch is off by default (`bmllm.touch=on` enables it). It was
  verified on the phone on 2026-12-16; its pin driver changed on 2026-12-22 and
  has not been retested there.
- Only one phone model is supported: the Xiaomi POCO F3 (`alioth`, SM8250 /
  Snapdragon 870). Everything else is NOT TESTED; do not deploy to other
  phones.
- No GPU or NPU acceleration on bare metal: native Adreno 650 compute is not
  implemented and Hexagon HMX/HTA are not supported; Hexagon HVX transport
  is BLOCKED on device (no firmware loaded, no DSP started; separate
  permission needed). Energy and HVX measurements are NOT TESTED.
- Paged inference is hosted-only; paged Q4_K_M in the kernel is NOT
  SUPPORTED. Persistent storage write paths and physical UFS access are
  BLOCKED; `userdata` and Android partitions are never touched.
- Hosted GitHub Actions CI does not currently run (account billing problem);
  local verification and release-gate runs are used instead. This is not a
  test result.
- OpenUnifiedNPU workspaces require the private `OpenUnifiedNPU` repository
  and are not part of the public build; the full internal release gate
  (`tools/release-gate.sh`) expects them.
- Android APKs built with `--dev` are developer-signed and not suitable for
  public distribution; the Hexagon device stages need separate owner
  approval.
- Model weights are not included. Large mixture-of-experts models (for
  example Qwen3-30B-A3B) are not supported.
- The project has no security certification. Security and conduct reports go
  through GitHub private vulnerability reporting (`SECURITY.md`).
