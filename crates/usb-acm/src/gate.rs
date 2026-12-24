//! When a console write may wait for the host.

/// Lets a full ring hold up the writer once. After that wait failed, nothing
/// waits again until the host has made room: a host that stopped reading must
/// not slow down every line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TxGate {
    stalled: bool,
}

impl TxGate {
    pub const fn new() -> Self {
        Self { stalled: false }
    }

    /// Whether a write of `need` bytes should wait, with `free` in the ring.
    pub fn should_wait(&mut self, free: usize, need: usize) -> bool {
        if free >= need {
            self.stalled = false;
            return false;
        }
        !self.stalled
    }

    /// The wait ended without room.
    pub fn gave_up(&mut self) {
        self.stalled = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_that_stopped_reading_is_waited_for_once() {
        let mut gate = TxGate::new();
        assert!(!gate.should_wait(100, 80));
        assert!(gate.should_wait(10, 80));
        assert!(gate.should_wait(10, 80), "still within the first wait");
        gate.gave_up();
        for _ in 0..1000 {
            assert!(!gate.should_wait(0, 80));
        }
        // It reads again: waiting is worth it once more.
        assert!(!gate.should_wait(4096, 80));
        assert!(gate.should_wait(10, 80));
    }
}
