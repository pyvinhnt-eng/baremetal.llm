//! The GPU heat limits, as pure decisions. Readings come from the `gpuss`
//! thermal zones in millidegrees Celsius.

/// Nothing is started at or above this.
pub const START_LIMIT_MC: i64 = 60_000;
/// The run stops with an error at or above this, checked after a submission.
pub const RUN_LIMIT_MC: i64 = 65_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeatError {
    /// No `gpuss` zone was found.
    NoSensor,
    /// A `gpuss` zone exists but gave no usable number.
    Unreadable,
    /// The hottest zone, at or above the limit.
    TooHot(i64),
}

impl core::fmt::Display for HeatError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            HeatError::NoSensor => write!(f, "no gpuss thermal zone is readable"),
            HeatError::Unreadable => write!(f, "a gpuss thermal zone is unreadable"),
            HeatError::TooHot(t) => write!(f, "GPU at {t} mC"),
        }
    }
}

/// One zone's `temp` file. Values outside 1..=150 degrees are refused: they
/// would mean a broken sensor or a different unit.
pub fn parse(text: &str) -> Option<i64> {
    let t: i64 = text.trim().parse().ok()?;
    (1_000..=150_000).contains(&t).then_some(t)
}

/// The hottest reading, if every zone is readable and below `limit`.
pub fn check(zones: &[Option<i64>], limit: i64) -> Result<i64, HeatError> {
    let mut hottest = None;
    for z in zones {
        hottest = hottest.max(Some(z.ok_or(HeatError::Unreadable)?));
    }
    match hottest {
        None => Err(HeatError::NoSensor),
        Some(t) if t >= limit => Err(HeatError::TooHot(t)),
        Some(t) => Ok(t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits() {
        let start = |z: &[Option<i64>]| check(z, START_LIMIT_MC);
        let run = |z: &[Option<i64>]| check(z, RUN_LIMIT_MC);
        assert_eq!(start(&[]), Err(HeatError::NoSensor));
        assert_eq!(run(&[]), Err(HeatError::NoSensor));
        assert_eq!(start(&[Some(30_600), None]), Err(HeatError::Unreadable));
        assert_eq!(start(&[Some(30_600), Some(59_999)]), Ok(59_999));
        assert_eq!(
            start(&[Some(60_000), Some(30_000)]),
            Err(HeatError::TooHot(60_000))
        );
        assert_eq!(run(&[Some(64_999)]), Ok(64_999));
        assert_eq!(
            run(&[Some(30_000), Some(65_000)]),
            Err(HeatError::TooHot(65_000))
        );
    }

    #[test]
    fn readings() {
        assert_eq!(parse("30600\n"), Some(30_600));
        for bad in ["", "x", "-1", "0", "45", "999", "150001"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
