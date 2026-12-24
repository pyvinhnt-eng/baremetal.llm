//! `compute::hadamard` against golden vectors from the pinned llama.cpp
//! `ggml_mul_mat` with the Hadamard hint (`hadamard_ref.cpp`), plus algebraic
//! and mutation checks.

use compute::hadamard::{
    apply_signs, fwht_blocks, permute_heads, rotate_row, HeadPerm, Rotation, Signs,
};

fn next(x: &mut u32) -> u32 {
    *x ^= *x << 13;
    *x ^= *x >> 17;
    *x ^= *x << 5;
    *x
}

/// Same deterministic input and ±1 table as the C++ generator.
fn input(width: usize) -> (Vec<f32>, Vec<i8>) {
    let mut a = (width as u32).wrapping_mul(2_654_435_761).wrapping_add(1);
    let mut b = a ^ 0xa5a5_a5a5;
    let mut values = Vec::new();
    let mut signs = Vec::new();
    for _ in 0..width {
        let x = next(&mut a);
        values
            .push(((x >> 8) as i32 - 8_388_608) as f32 / 65536.0 * (1u32 << (x & 7)) as f32 / 16.0);
        signs.push(if next(&mut b) & 1 == 1 { -1 } else { 1 });
    }
    (values, signs)
}

fn fnv(v: &[f32]) -> u64 {
    v.iter()
        .flat_map(|x| x.to_bits().to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn rotate(src: &[f32], rotation: &Rotation<'_>) -> Vec<f32> {
    let mut dst = vec![0.0; src.len()];
    assert!(rotate_row(src, &mut dst, rotation));
    dst
}

#[test]
fn golden_vectors_bit_exact() {
    let mut cases = 0;
    for line in include_str!("hadamard_golden.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| f[i].parse::<usize>().unwrap();
        let hex = |i: usize| u64::from_str_radix(f[i], 16).unwrap();
        let (width, block_size, mode, hd, nk, rep) = (n(0), n(1), n(2), n(3), n(4), n(5));
        let (src, d) = input(width);
        assert_eq!(fnv(&src), hex(6), "input generator: {line}");
        let signs = match mode {
            0 => Signs::Identity,
            1 => Signs::Pre(&d),
            2 => Signs::Post(&d),
            _ => panic!("mode"),
        };
        let perm = (rep > 1).then_some(HeadPerm { hd, nk, rep });
        let rotation = Rotation {
            block_size,
            signs,
            perm,
        };
        assert_eq!(fnv(&rotate(&src, &rotation)), hex(7), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 36);
}

#[test]
fn small_vector_by_hand() {
    let mut x = [1.0, 2.0, 3.0, 4.0, 1.0, 0.0, 0.0, 0.0];
    assert!(fwht_blocks(&mut x, 4));
    assert_eq!(x, [5.0, -1.0, -2.0, 0.0, 0.5, 0.5, 0.5, 0.5]);
}

#[test]
fn permutation_direction_by_hand() {
    // hd = 2, nk = 3, rep = 2: tiled [hd, nk, rep] -> grouped [hd, rep, nk].
    let src: Vec<f32> = (0..12).map(|i| i as f32).collect();
    let mut dst = [0.0; 12];
    let perm = HeadPerm {
        hd: 2,
        nk: 3,
        rep: 2,
    };
    assert!(permute_heads(&src, &mut dst, perm));
    assert_eq!(
        dst,
        [0.0, 1.0, 6.0, 7.0, 2.0, 3.0, 8.0, 9.0, 4.0, 5.0, 10.0, 11.0]
    );
}

#[test]
fn transform_is_its_own_inverse() {
    for width in [5120, 6144, 17408] {
        for block in [1, 2, 4, 64, 512, 1024] {
            let (src, _) = input(width);
            let mut x = src.clone();
            assert!(fwht_blocks(&mut x, block));
            assert!(fwht_blocks(&mut x, block));
            for (a, b) in x.iter().zip(&src) {
                assert!((a - b).abs() <= 2e-2, "{width} {block}: {a} vs {b}");
            }
        }
    }
}

#[test]
fn wrong_operation_order_changes_the_answer() {
    let (src, d) = input(6144);
    let perm = HeadPerm {
        hd: 128,
        nk: 16,
        rep: 3,
    };
    let rotation = |signs, perm| Rotation {
        block_size: 1024,
        signs,
        perm,
    };
    let pre = rotate(&src, &rotation(Signs::Pre(&d), Some(perm)));
    let post = rotate(&src, &rotation(Signs::Post(&d), Some(perm)));
    // Swapping D and H.
    assert_ne!(pre, post);
    // Dropping P.
    assert_ne!(pre, rotate(&src, &rotation(Signs::Pre(&d), None)));
    assert_ne!(post, rotate(&src, &rotation(Signs::Post(&d), None)));
    // Applying P after H.
    for (signs, right) in [(Signs::Pre(&d[..]), pre), (Signs::Post(&d[..]), post)] {
        let unpermuted = rotate(&src, &rotation(signs, None));
        let mut wrong = vec![0.0; src.len()];
        assert!(permute_heads(&unpermuted, &mut wrong, perm));
        assert_ne!(wrong, right);
    }
}

#[test]
fn bad_sizes_are_refused_and_leave_output_untouched() {
    let (src, d) = input(16);
    let ok = Rotation {
        block_size: 4,
        signs: Signs::Identity,
        perm: None,
    };
    let bad = [
        Rotation {
            block_size: 0,
            ..ok
        },
        Rotation {
            block_size: 3,
            ..ok
        },
        Rotation {
            block_size: 32,
            ..ok
        },
        Rotation {
            signs: Signs::Pre(&d[..15]),
            ..ok
        },
        Rotation {
            signs: Signs::Post(&d[..8]),
            ..ok
        },
        Rotation {
            perm: Some(HeadPerm {
                hd: 4,
                nk: 2,
                rep: 3,
            }),
            ..ok
        },
        Rotation {
            perm: Some(HeadPerm {
                hd: 0,
                nk: 4,
                rep: 4,
            }),
            ..ok
        },
        Rotation {
            perm: Some(HeadPerm {
                hd: usize::MAX,
                nk: 2,
                rep: 2,
            }),
            ..ok
        },
    ];
    let mut dst = [7.0; 16];
    for rotation in &bad {
        assert!(!rotate_row(&src, &mut dst, rotation), "{rotation:?}");
    }
    assert!(!rotate_row(&src, &mut dst[..12], &ok));
    assert_eq!(dst, [7.0; 16]);

    let mut x = [1.0; 6];
    assert!(!fwht_blocks(&mut x, 4));
    assert!(!apply_signs(&mut x, &d));
    assert_eq!(x, [1.0; 6]);
}
