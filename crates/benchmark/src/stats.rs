//! Small-sample summary statistics for latency samples (`no_std`, no libm).
//!
//! Definitions (all over the sample vector, units preserved from input):
//! * median — middle value or mean of the two middle values;
//! * p95 — nearest-rank: element at 1-based rank `ceil(0.95 * n)`;
//! * MAD — median absolute deviation from the median (unscaled);
//! * stddev — sample standard deviation (Bessel-corrected, `n - 1`);
//! * 95% CI — `mean ± t(0.975, df=n-1) * s / sqrt(n)` using a two-sided
//!   Student-t table for `df = 1..=120` (standard critical values rounded to
//!   4 decimal places) and the normal 1.96 factor for `df > 120`
//!   (documented approximation). `n < 2` has no CI.
//!
//! Square-root policy (audit H-N3/H-A5): this crate keeps exactly one `f64`
//! sqrt ([`sqrt_f64`]). `backend_scalar::sqrtf` is an `f32` inference kernel
//! helper; statistics need `f64` precision/range for squared nanosecond
//! samples and confidence intervals, and `benchmark` must remain independent
//! of any specific compute backend. The two are therefore intentionally not
//! shared.

use alloc::vec::Vec;

/// Summary of one latency/throughput sample vector.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SummaryStats {
    pub n: usize,
    pub min: f64,
    pub median: f64,
    pub p95: f64,
    pub mad: f64,
    pub mean: f64,
    /// Sample standard deviation (`n - 1` denominator); 0.0 when `n < 2`.
    pub stddev: f64,
    pub ci95_low: Option<f64>,
    pub ci95_high: Option<f64>,
}

/// `no_std` `f64` square root (exponent halving + Newton iteration).
///
/// This is the single `f64` sqrt in `crates/benchmark`. It is not shared with
/// `backend_scalar::sqrtf` because that helper is `f32` (insufficient
/// precision/range for variance and confidence-interval arithmetic over
/// nanosecond samples), and `benchmark` is platform/backend independent.
pub fn sqrt_f64(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || x.is_infinite() {
        return x;
    }
    if x < f64::MIN_POSITIVE {
        // Subnormal: scale up into the normal range, then rescale.
        return sqrt_f64(x * 18_014_398_509_481_984.0) / 134_217_728.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let half = exp.div_euclid(2);
    let odd = exp.rem_euclid(2);
    let mut y = f64::from_bits(((half + 1023) as u64) << 52);
    if odd != 0 {
        y *= core::f64::consts::SQRT_2;
    }
    for _ in 0..8 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    // Nearest rank: 1-based ceil(p * n), clamped to [1, n].
    let x = p * n as f64;
    let mut rank = x as usize;
    if x > rank as f64 {
        rank += 1;
    }
    let rank = rank.clamp(1, n);
    sorted[rank - 1]
}

fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

fn sort_samples(samples: &[u64]) -> Vec<f64> {
    let mut v: Vec<f64> = samples.iter().map(|&x| x as f64).collect();
    v.sort_unstable_by(|a, b| a.total_cmp(b));
    v
}

/// Two-sided 95% Student-t critical value for `df` degrees of freedom.
///
/// Exact tabulated t(0.975, df) for `df = 1..=120` (rounded to 4 decimal
/// places); `df > 120` uses the standard normal approximation `1.96`.
pub fn t_critical_95(df: usize) -> f64 {
    const TABLE: [f64; 120] = [
        12.7062, 4.3027, 3.1824, 2.7764, 2.5706, 2.4469, 2.3646, 2.3060, 2.2622, 2.2281, 2.2010,
        2.1788, 2.1604, 2.1448, 2.1314, 2.1199, 2.1098, 2.1009, 2.0930, 2.0860, 2.0796, 2.0739,
        2.0687, 2.0639, 2.0595, 2.0555, 2.0518, 2.0484, 2.0452, 2.0423, 2.0395, 2.0369, 2.0345,
        2.0322, 2.0301, 2.0281, 2.0262, 2.0244, 2.0227, 2.0211, 2.0195, 2.0181, 2.0167, 2.0154,
        2.0141, 2.0129, 2.0117, 2.0106, 2.0096, 2.0086, 2.0076, 2.0066, 2.0057, 2.0049, 2.0040,
        2.0032, 2.0025, 2.0017, 2.0010, 2.0003, 1.9996, 1.9990, 1.9983, 1.9977, 1.9971, 1.9966,
        1.9960, 1.9955, 1.9949, 1.9944, 1.9939, 1.9935, 1.9930, 1.9925, 1.9921, 1.9917, 1.9913,
        1.9908, 1.9905, 1.9901, 1.9897, 1.9893, 1.9890, 1.9886, 1.9883, 1.9879, 1.9876, 1.9873,
        1.9870, 1.9867, 1.9864, 1.9861, 1.9858, 1.9855, 1.9853, 1.9850, 1.9847, 1.9845, 1.9842,
        1.9840, 1.9837, 1.9835, 1.9833, 1.9830, 1.9828, 1.9826, 1.9824, 1.9822, 1.9820, 1.9818,
        1.9816, 1.9814, 1.9812, 1.9810, 1.9808, 1.9806, 1.9804, 1.9803, 1.9801, 1.9799,
    ];
    if df == 0 {
        return f64::NAN;
    }
    if df <= 120 {
        TABLE[df - 1]
    } else {
        1.96
    }
}

/// Computes all summary statistics for `samples`.
pub fn summarize(samples: &[u64]) -> SummaryStats {
    let n = samples.len();
    if n == 0 {
        return SummaryStats::default();
    }
    let sorted = sort_samples(samples);
    let min = sorted[0];
    let median = median_sorted(&sorted);
    let p95 = quantile_sorted(&sorted, 0.95);
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let stddev = if n >= 2 {
        let sq = sorted
            .iter()
            .map(|&x| {
                let d = x - mean;
                d * d
            })
            .sum::<f64>();
        sqrt_f64(sq / (n - 1) as f64)
    } else {
        0.0
    };
    let mut dev: Vec<f64> = sorted.iter().map(|&x| (x - median).abs()).collect();
    dev.sort_unstable_by(|a, b| a.total_cmp(b));
    let mad = median_sorted(&dev);
    let (ci95_low, ci95_high) = if n >= 2 {
        let half = t_critical_95(n - 1) * stddev / sqrt_f64(n as f64);
        (Some(mean - half), Some(mean + half))
    } else {
        (None, None)
    };
    SummaryStats {
        n,
        min,
        median,
        p95,
        mad,
        mean,
        stddev,
        ci95_low,
        ci95_high,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqrt_accuracy() {
        for &x in &[0.0, 1.0, 2.0, 4.0, 9.0, 1e-6, 1e12, 12345.678] {
            let got = sqrt_f64(x);
            let want = x.sqrt();
            assert!(
                (got - want).abs() <= want.abs() * 1e-12 + 1e-300,
                "sqrt({x}) = {got}, want {want}"
            );
        }
        assert!(sqrt_f64(-1.0).is_nan());
        assert!(sqrt_f64(f64::NAN).is_nan());
        // Subnormal input.
        let small = 1e-320;
        let got = sqrt_f64(small);
        assert!((got - small.sqrt()).abs() < 1e-160);
    }

    #[test]
    fn median_p95_mad() {
        // Sorted 1..=20: median = 10.5, p95 nearest rank = ceil(19) = 19,
        // MAD = median of |i-10.5| -> values 0.5..9.5 twice -> 5.0.
        let samples: Vec<u64> = (1..=20).collect();
        let s = summarize(&samples);
        assert_eq!(s.n, 20);
        assert_eq!(s.min, 1.0);
        assert_eq!(s.median, 10.5);
        assert_eq!(s.p95, 19.0);
        assert_eq!(s.mad, 5.0);
        assert_eq!(s.mean, 10.5);
        let want_sd = (35.0f64).sqrt(); // sample variance of 1..20 = 20*21/12
        assert!((s.stddev - want_sd).abs() < 1e-12);
        // CI uses t(0.975, df=19) = 2.093.
        let half = 2.093 * want_sd / sqrt_f64(20.0);
        assert!((s.ci95_low.unwrap() - (10.5 - half)).abs() < 1e-9);
        assert!((s.ci95_high.unwrap() - (10.5 + half)).abs() < 1e-9);
    }

    #[test]
    fn odd_and_small_samples() {
        let s = summarize(&[5, 1, 3]);
        assert_eq!(s.median, 3.0);
        assert_eq!(s.p95, 5.0);
        assert_eq!(s.mad, 2.0);
        assert_eq!(s.mean, 3.0);
        assert_eq!(s.stddev, 2.0);

        let one = summarize(&[42]);
        assert_eq!(one.n, 1);
        assert_eq!(one.median, 42.0);
        assert_eq!(one.stddev, 0.0);
        assert!(one.ci95_low.is_none());

        let empty = summarize(&[]);
        assert_eq!(empty.n, 0);
        assert!(empty.ci95_low.is_none());
    }

    #[test]
    fn t_table_values() {
        assert_eq!(t_critical_95(1), 12.7062);
        assert_eq!(t_critical_95(5), 2.5706);
        assert_eq!(t_critical_95(30), 2.0423);
        // Regression checks for H-N2: tabulated up to df=120, then 1.96.
        assert_eq!(t_critical_95(31), 2.0395);
        assert_eq!(t_critical_95(60), 2.0003);
        assert_eq!(t_critical_95(120), 1.9799);
        assert_eq!(t_critical_95(121), 1.96);
        assert!(t_critical_95(0).is_nan());
    }
}
