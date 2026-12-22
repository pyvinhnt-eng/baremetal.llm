//! Portable `no_std` scalar math helpers shared by the reference backend and
//! inference-core (sampler, attention scaling). Vector backends may keep
//! backend-local vectorised approximations validated against these.

/// `sqrt` for `no_std` (Newton iteration from a bit-hack seed, then refine).
#[inline]
pub fn sqrtf(x: f32) -> f32 {
    if x <= 0.0 || x.is_nan() || x.is_infinite() {
        return if x == 0.0 || x.is_infinite() {
            x
        } else {
            f32::NAN
        };
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..4 {
        y = 0.5 * (y + x / y);
    }
    y
}

/// `exp` for `no_std`: range reduction to 2^k · e^r, |r| <= ln2/2,
/// degree-7 Taylor polynomial. Relative error < 2e-7 over the f32 range.
#[inline]
pub fn expf(x: f32) -> f32 {
    if x.is_nan() {
        return x;
    }
    if x > 88.72 {
        return f32::INFINITY;
    }
    if x < -103.97 {
        return 0.0;
    }
    const LN2: f32 = core::f32::consts::LN_2;
    let kf = x / LN2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i32
    } else {
        (kf - 0.5) as i32
    };
    // Cody–Waite: LN2 = LN2_HI + LN2_LO with LN2_HI exactly representable in few bits.
    const LN2_HI: f32 = 0.693_145_75;
    const LN2_LO: f32 = 1.428_606_8e-6;
    let r = (x - k as f32 * LN2_HI) - k as f32 * LN2_LO;
    let mut p = 1.0 / 5040.0;
    p = p * r + 1.0 / 720.0;
    p = p * r + 1.0 / 120.0;
    p = p * r + 1.0 / 24.0;
    p = p * r + 1.0 / 6.0;
    p = p * r + 0.5;
    p = p * r + 1.0;
    p = p * r + 1.0;
    // Scale by 2^k in two steps to stay in range for subnormal results.
    let k1 = k / 2;
    let k2 = k - k1;
    p * f32::from_bits(((k1 + 127) as u32) << 23) * f32::from_bits(((k2 + 127) as u32) << 23)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_helpers() {
        for &v in &[0.25f32, 1.0, 2.0, 1e-6, 12345.0] {
            assert!((sqrtf(v) - v.sqrt()).abs() <= v.sqrt() * 1e-6);
        }
        for i in -800..800 {
            let v = i as f32 / 10.0;
            let r = v.exp();
            assert!((expf(v) - r).abs() <= r * 3e-7, "exp({v})");
        }
    }
}
