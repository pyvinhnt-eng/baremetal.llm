//! `t2` against its definition, weight by weight, over every byte value at
//! every place in a block.

use adreno_repack::{t2, T2_DATA_WORDS};
use compute::TQ1_0_BLOCK_BYTES;

#[test]
fn every_weight_is_where_the_layout_says() {
    let file: Vec<u8> = (0..256usize)
        .flat_map(|b| (0..TQ1_0_BLOCK_BYTES).map(move |i| (b + 37 * i) as u8))
        .collect();
    let mut scale = vec![0; 256];
    let mut data = vec![0; 256 * T2_DATA_WORDS];
    t2(&file, &mut scale, &mut data).unwrap();
    for (block, words) in file
        .chunks(TQ1_0_BLOCK_BYTES)
        .zip(data.chunks(T2_DATA_WORDS))
    {
        for (n, trit) in compute::tq1_0_trits(block).into_iter().enumerate() {
            let shift = 8 * (n % 4) + 2 * (n / 4 % 4);
            assert_eq!((words[n / 16] >> shift & 3) as i8 - 1, trit, "weight {n}");
        }
    }
}

/// `cargo test --release -p adreno-repack --test t2_bits -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn speed() {
    let file: Vec<u8> = (0..TQ1_0_BLOCK_BYTES << 18)
        .map(|i| (i * 31) as u8)
        .collect();
    let mut scale = vec![0; 1 << 18];
    let mut data = vec![0; T2_DATA_WORDS << 18];
    let start = std::time::Instant::now();
    for _ in 0..10 {
        t2(&file, &mut scale, &mut data).unwrap();
    }
    let mb = 10.0 * file.len() as f64 / 1e6;
    eprintln!("t2: {:.0} MB/s", mb / start.elapsed().as_secs_f64());
}
