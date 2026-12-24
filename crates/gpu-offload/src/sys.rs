//! What the backend needs from its surroundings: a lock, a clock and somewhere
//! for messages. std's, or without the `std` feature what [`set_host`] gave.

#[cfg(feature = "std")]
mod imp {
    pub(crate) use std::time::Instant;

    /// std's, whose poisoning is ignored: every holder leaves a usable state.
    pub(crate) struct Mutex<T>(std::sync::Mutex<T>);

    impl<T> Mutex<T> {
        pub(crate) fn new(value: T) -> Self {
            Mutex(std::sync::Mutex::new(value))
        }
        pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, T> {
            self.0.lock().unwrap_or_else(|p| p.into_inner())
        }
        pub(crate) fn get_mut(&mut self) -> &mut T {
            self.0.get_mut().unwrap_or_else(|p| p.into_inner())
        }
    }

    pub(crate) type Guard<'a, T> = std::sync::MutexGuard<'a, T>;

    pub(crate) fn warn(message: core::fmt::Arguments<'_>) {
        eprintln!("{message}");
    }
}

#[cfg(not(feature = "std"))]
mod imp {
    use core::fmt::Arguments;
    use core::time::Duration;

    pub(crate) use spin_mutex::{Guard, Mutex};

    type Say = fn(Arguments<'_>);

    static HOST: Mutex<Option<(fn() -> Duration, Say)>> = Mutex::new(None);

    /// `clock` gives the time since any fixed point, never going back; `say`
    /// prints one line. Without them times are zero and messages are lost.
    pub fn set_host(clock: fn() -> Duration, say: Say) {
        *HOST.lock() = Some((clock, say));
    }

    pub(crate) fn warn(message: Arguments<'_>) {
        let host = *HOST.lock();
        if let Some((_, say)) = host {
            say(message);
        }
    }

    #[derive(Clone, Copy)]
    pub(crate) struct Instant(Duration);

    impl Instant {
        pub(crate) fn now() -> Self {
            let host = *HOST.lock();
            Instant(host.map_or(Duration::ZERO, |(clock, _)| clock()))
        }
        pub(crate) fn elapsed(&self) -> Duration {
            Self::now().duration_since(*self)
        }
        pub(crate) fn duration_since(&self, earlier: Self) -> Duration {
            self.0.saturating_sub(earlier.0)
        }
    }
}

#[cfg(not(feature = "std"))]
pub use imp::set_host;
pub(crate) use imp::{warn, Guard, Instant, Mutex};
