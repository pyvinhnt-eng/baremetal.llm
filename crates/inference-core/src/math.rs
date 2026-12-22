//! Portable `no_std` transcendental helpers used by RoPE and sampling.
//!
//! `core` has no `sinf`/`cosf`/`ln`, so trigonometry and `ln` are implemented
//! with argument reduction and polynomial series in `f64`, rounded to `f32`.
//! Scalar `expf`/`sqrtf` live once in `compute::math` and are reused here;
//! the AArch64 vector `exp_ps` is a backend-local fast path validated against
//! `compute::math::expf`.

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7FF) as i32 - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1u32;
    while k <= 24 {
        term *= t2;
        sum += term / (2 * k + 1) as f64;
        k += 1;
    }
    let ln_m = 2.0 * sum;
    ln_m + exp as f64 * core::f64::consts::LN_2
}

/// Returns `(sin(x), cos(x))` in f64 using quadrant reduction.
pub fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let two_pi = core::f64::consts::TAU;
    let mut xr = x;
    if !(-two_pi..=two_pi).contains(&xr) {
        xr -= (xr / two_pi) as i64 as f64 * two_pi;
    }
    let frac_pi_2 = core::f64::consts::FRAC_PI_2;
    let kf = xr / frac_pi_2;
    let q = if kf >= 0.0 {
        (kf + 0.5) as i64
    } else {
        (kf - 0.5) as i64
    };
    let r = xr - q as f64 * frac_pi_2;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0
                            + r2 * (1.0 / 479_001_600.0 + r2 * (-1.0 / 87_178_291_200.0)))))));
    match (q & 3) as i32 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub fn sin_cos_f32(x: f32) -> (f32, f32) {
    let (s, c) = sin_cos_f64(f64::from(x));
    (s as f32, c as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ln_and_shared_exp() {
        for &x in &[0.1f64, 0.5, 1.0, 2.0, 10.0, 100.0, 1e-6] {
            let l = ln_f64(x);
            let e = f64::from(compute::math::expf(l as f32));
            assert!((e - x).abs() <= x * 1e-5, "x={x} e={e}");
        }
        for &v in &[-20.0f32, -1.0, 0.0, 1.0, 5.0, 40.0] {
            let a = compute::math::expf(v);
            let b = (v as f64).exp() as f32;
            assert!((a - b).abs() <= b.abs() * 1e-5 + 1e-12, "v={v} {a} {b}");
        }
    }

    #[test]
    fn trigonometry() {
        for i in -1000..=1000 {
            let x = i as f64 * 0.01;
            let (s, c) = sin_cos_f64(x);
            assert!((s - x.sin()).abs() < 1e-12, "sin {x}");
            assert!((c - x.cos()).abs() < 1e-12, "cos {x}");
        }
        for i in -1000..=1000 {
            let x = i as f32 * 0.1;
            let (s, c) = sin_cos_f32(x);
            assert!((s - x.sin()).abs() < 1e-5, "sinf {x}");
            assert!((c - x.cos()).abs() < 1e-5, "cosf {x}");
        }
    }

    #[test]
    fn shared_sqrt() {
        assert!((compute::math::sqrtf(2.0) - core::f32::consts::SQRT_2).abs() < 1e-6);
    }
}
