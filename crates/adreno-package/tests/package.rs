//! Parser tests over the committed packages from `tools/adreno-compiler`.

use adreno_package::{checksum, Element, Error, Package, ParamKind, HEADER_SIZE, REGID_NONE};

macro_rules! artifact {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!(
                "../../../tools/adreno-compiler/artifacts/",
                $name,
                ".akp"
            ))
            .as_slice(),
        )
    };
}

const ALL: [(&str, &[u8]); 7] = [
    artifact!("noop"),
    artifact!("add_i32"),
    artifact!("add_f32"),
    artifact!("mul_f32"),
    artifact!("dot_f32"),
    artifact!("gemv_f32"),
    artifact!("gemm_f32"),
];

fn bytes(name: &str) -> Vec<u8> {
    ALL.iter().find(|a| a.0 == name).unwrap().1.to_vec()
}

fn fix_crc(b: &mut [u8]) {
    if b.len() >= 16 {
        let c = checksum(b).to_le_bytes();
        b[12..16].copy_from_slice(&c);
    }
}

/// Patches bytes, repairs the checksum and expects `want`.
fn rejects_in(name: &str, at: usize, patch: &[u8], want: Error) {
    let mut b = bytes(name);
    b[at..at + patch.len()].copy_from_slice(patch);
    fix_crc(&mut b);
    assert_eq!(
        Package::parse(&b).err(),
        Some(want),
        "{name} @{at} {patch:?}"
    );
}

fn rejects(at: usize, patch: &[u8], want: Error) {
    rejects_in("add_f32", at, patch, want);
}

fn h(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}

fn w(v: u32) -> [u8; 4] {
    v.to_le_bytes()
}

#[test]
fn committed_packages_parse() {
    for (name, b) in ALL {
        let p = Package::parse(b).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(
            p.code().len(),
            (p.instr_count as usize * 8).next_multiple_of(128),
            "{name}"
        );
        assert_eq!(p.params().map(|p| u32::from(p.size())).sum::<u32>(), {
            u32::from(p.push_bytes)
        });
    }
}

#[test]
fn metadata_of_known_kernels() {
    let b = bytes("add_f32");
    let p = Package::parse(&b).unwrap();
    assert_eq!(p.local_size, [64, 1, 1]);
    assert_eq!((p.push_bytes, p.constlen_vec4), (28, 4));
    let params: Vec<_> = p.params().collect();
    assert_eq!(params.len(), 4);
    assert_eq!(
        (params[0].kind, params[0].element),
        (ParamKind::Pointer, Element::F32)
    );
    assert!(params[0].read && !params[0].write);
    assert!(params[2].write && !params[2].read);
    assert_eq!((params[3].kind, params[3].offset), (ParamKind::Scalar, 24));

    let b = bytes("dot_f32");
    let p = Package::parse(&b).unwrap();
    assert_eq!(p.shared_bytes, 256);
    assert_ne!(p.flags & adreno_package::flags::HAS_BARRIER, 0);

    let b = bytes("noop");
    let p = Package::parse(&b).unwrap();
    assert_eq!((p.push_bytes, p.params().count()), (0, 0));
    assert_eq!(p.local_id_regid, REGID_NONE);
}

#[test]
fn rejects_truncation_and_trailing_bytes() {
    let b = bytes("add_f32");
    for len in 0..b.len() {
        assert_eq!(
            Package::parse(&b[..len]).err(),
            Some(Error::Truncated),
            "{len}"
        );
    }
    let mut long = b.clone();
    long.push(0);
    assert_eq!(Package::parse(&long).err(), Some(Error::BadSize));
}

#[test]
fn rejects_corruption() {
    let good = bytes("add_f32");
    // Any single flipped bit is caught, by a field check or by CRC-32.
    for at in 0..good.len() {
        for bit in 0..8 {
            let mut b = good.clone();
            b[at] ^= 1 << bit;
            assert!(Package::parse(&b).is_err(), "byte {at} bit {bit}");
        }
    }
    let mut b = good.clone();
    b[HEADER_SIZE] ^= 1;
    assert_eq!(Package::parse(&b).err(), Some(Error::Checksum));
}

#[test]
fn rejects_header_identity() {
    rejects(0, b"XXXX", Error::BadMagic);
    rejects(4, &h(2), Error::BadVersion);
    rejects(6, &h(172), Error::BadVersion);
    rejects(8, &w(u32::MAX), Error::Truncated);
    rejects(8, &w(HEADER_SIZE as u32), Error::BadSize);
    rejects(16, &w(7), Error::UnsupportedGpu);
    rejects(20, &w(660), Error::UnsupportedGpu);
    rejects(20, &w(630), Error::UnsupportedGpu);
}

#[test]
fn rejects_unknown_features() {
    rejects(24, &w(32), Error::UnsupportedFeature);
    rejects(28, &w(8), Error::UnsupportedFeature);
    rejects(66, &h(1), Error::UnsupportedFeature);
    rejects(82, &h(1), Error::UnsupportedFeature);
    rejects(102, &h(1), Error::UnsupportedFeature);
}

#[test]
fn rejects_bad_offsets_and_overflow() {
    for at in [32, 92, 96] {
        rejects(at, &w(0), Error::BadOffset);
        rejects(at, &w(u32::MAX), Error::BadOffset);
        rejects(at, &w(HEADER_SIZE as u32 + 8), Error::BadOffset);
    }
    rejects(36, &w(u32::MAX - 127), Error::Resource);
    rejects(36, &w(128 * 1024), Error::Resource);
    // Shorter or longer code moves the later regions.
    rejects(36, &w(128), Error::BadOffset);
    rejects(36, &w(384), Error::BadOffset);
}

#[test]
fn rejects_bad_code() {
    rejects(36, &w(0), Error::BadCode);
    rejects(36, &w(255), Error::BadCode);
    rejects(40, &w(31), Error::BadCode);
    rejects(40, &w(u32::MAX), Error::BadCode);
    rejects(44, &w(8), Error::BadCode);
    rejects(40, &w(37), Error::BadCode);
    rejects(48, &w(0), Error::BadCode);
    rejects(48, &w(1), Error::BadCode);
    rejects(48, &w(u32::MAX), Error::BadCode);
    rejects(76, &w(64), Error::BadCode);
    // A texture-category instruction.
    rejects(HEADER_SIZE + 4, &w(5 << 29), Error::UnsupportedInstruction);
    // No `end`: noop's only one replaced by a nop.
    rejects_in("noop", HEADER_SIZE, &[0; 8], Error::BadCode);
}

#[test]
fn rejects_excessive_resources() {
    rejects(52, &h(49), Error::Resource);
    rejects(54, &h(97), Error::Resource);
    rejects(56, &h(65), Error::Resource);
    rejects(58, &h(257), Error::Resource);
    rejects(60, &h(0), Error::Resource);
    rejects(60, &h(1025), Error::Resource);
    rejects(62, &h(64), Error::Resource);
    rejects(68, &w(32 * 1024 + 1), Error::Resource);
    rejects(72, &w(8 * 1024 + 1), Error::Resource);
    rejects(80, &[0xfd], Error::Resource);
    rejects(81, &[0xff], Error::Resource);
    let mut b = bytes("add_f32");
    for at in [60, 62, 64] {
        b[at..at + 2].copy_from_slice(&h(u16::MAX));
    }
    fix_crc(&mut b);
    assert_eq!(Package::parse(&b).err(), Some(Error::Resource));
}

#[test]
fn rejects_bad_constant_layout() {
    rejects(58, &h(1), Error::BadConstants); // constlen no longer covers push
    rejects(84, &h(2), Error::BadConstants);
    rejects(84, &h(16), Error::BadConstants);
    rejects(86, &h(30), Error::BadConstants);
    rejects(86, &h(u16::MAX - 3), Error::BadConstants);
    rejects(88, &h(8), Error::BadConstants); // position without immediates
    rejects(90, &h(1025), Error::BadConstants);
    rejects_in("noop", 84, &h(4), Error::BadConstants);
}

/// add_f32 rebuilt with `n` immediates at `dword`.
fn with_immediates(dword: u16, n: u16) -> Vec<u8> {
    let mut b = bytes("add_f32");
    let at = u32::from_le_bytes(b[92..96].try_into().unwrap()) as usize;
    let extra: Vec<u8> = (0..u32::from(n)).flat_map(w).collect();
    b.splice(at..at, extra);
    let total = w(b.len() as u32);
    b[8..12].copy_from_slice(&total);
    b[88..90].copy_from_slice(&h(dword));
    b[90..92].copy_from_slice(&h(n));
    b[96..100].copy_from_slice(&w((at + usize::from(n) * 4) as u32));
    fix_crc(&mut b);
    b
}

#[test]
fn immediates_are_checked_and_returned() {
    let b = with_immediates(8, 4);
    let p = Package::parse(&b).unwrap();
    assert_eq!(p.immediates().collect::<Vec<_>>(), [0, 1, 2, 3]);
    for (dword, n) in [(4, 4), (16, 4), (8, 12), (10, 4)] {
        let b = with_immediates(dword, n);
        assert_eq!(
            Package::parse(&b).err(),
            Some(Error::BadConstants),
            "{dword} {n}"
        );
    }
}

#[test]
fn rejects_bad_bindings() {
    let b = bytes("add_f32");
    let table = u32::from_le_bytes(b[96..100].try_into().unwrap()) as usize;
    let bad = Error::BadBinding;
    rejects(table + 2, &[0], bad); // kind
    rejects(table + 2, &[3], bad);
    rejects(table + 3, &[3], bad); // pointer with scalar element
    rejects(table + 4, &[0], bad); // access
    rejects(table + 4, &[4], bad);
    rejects(table + 5, &[0], bad); // alignment
    rejects(table + 5, &[31], bad);
    rejects(table + 6, &h(1), bad); // reserved
    rejects(table, &h(4), bad); // misaligned pointer
    rejects(table + 8, &h(0), bad); // overlap
    rejects(table + 24, &h(28), bad); // outside the push block
    rejects(table + 24, &h(u16::MAX - 3), bad);
    rejects(table + 24 + 4, &[2], bad); // writable scalar
    rejects(100, &h(17), bad);
}

#[test]
fn random_mutations_never_panic() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut rand = move |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    let mut accepted = 0u32;
    for round in 0..200_000 {
        let mut b = ALL[rand(ALL.len())].1.to_vec();
        for _ in 0..=rand(6) {
            // Mostly header and tail fields, where the layout lives.
            let at = match rand(4) {
                0 => rand(b.len()),
                1 => b.len() - 1 - rand(b.len().min(48)),
                _ => rand(HEADER_SIZE.min(b.len())),
            };
            let value = [0, 1, 0x7f, 0x80, 0xff, rand(256) as u8][rand(6)];
            let run = [1, 2, 4][rand(3)].min(b.len() - at);
            b[at..at + run].fill(value);
        }
        if rand(8) == 0 {
            b.truncate(rand(b.len()) + 1);
        }
        if rand(8) == 0 {
            b.extend(std::iter::repeat_n(0, rand(64)));
        }
        if round % 4 != 0 {
            let len = w(b.len() as u32);
            if round % 2 == 0 && b.len() >= 12 {
                b[8..12].copy_from_slice(&len);
            }
            fix_crc(&mut b);
        }
        if let Ok(p) = Package::parse(&b) {
            accepted += 1;
            assert!(p.code().len() <= b.len());
            assert!(p.params().count() <= usize::from(adreno_package::MAX_PARAMS));
            assert!(p.immediates().count() <= 1024);
        }
    }
    // The CRC-repaired rounds reach past the header checks.
    assert!(accepted > 1000, "{accepted}");
}

/// A texel buffer kernel: `isam` is accepted only in the plain form and only
/// for a declared texture.
#[test]
fn texel_buffers_and_isam_are_checked() {
    let (name, good) = artifact!("gemv_q4r1_tex_dp2");
    let p = Package::parse(good).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let texels: Vec<_> = p.params().filter(|p| p.texel).collect();
    assert_eq!(texels.len(), 1);
    assert_eq!(
        (texels[0].offset, texels[0].align, texels[0].write),
        (0, 16, false)
    );
    let isam = (0..p.code().len() / 8)
        .find(|n| u32::from_le_bytes(p.code()[n * 8 + 4..][..4].try_into().unwrap()) >> 29 == 5)
        .expect("an isam");
    let at = HEADER_SIZE + isam * 8;
    let word = |i: usize| u32::from_le_bytes(good[at + i..][..4].try_into().unwrap());
    let (lo, hi) = (word(0), word(4));
    let count = p.params().count();
    let entry = good.len() - count * 8 + p.params().position(|p| p.texel).unwrap() * 8;
    let reject = |at: usize, patch: &[u8], want| {
        let mut b = good.to_vec();
        b[at..at + patch.len()].copy_from_slice(patch);
        fix_crc(&mut b);
        assert_eq!(Package::parse(&b).err(), Some(want), "@{at} {patch:?}");
    };
    let code = Error::UnsupportedInstruction;
    reject(at, &w(lo | (1 << 21)), code); // sampler slot 1
    reject(at, &w(lo | (1 << 25)), code); // texture slot 1
    reject(at + 4, &w(hi | (1 << 22)), code); // another cat5 opcode
    reject(at + 4, &w(hi | (1 << 19)), code); // indirect or bindless
    reject(at + 4, &w(hi | (1 << 16)), code); // .3d
    let bad = Error::BadBinding;
    reject(entry, &h(1), bad); // slot does not start at 0
    reject(entry + 3, &[1], bad); // element
    reject(entry + 4, &[3], bad); // writable
    reject(entry + 5, &[2], bad); // alignment
}
