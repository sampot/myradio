//! Reconnect backoff state machine (T1.10, FR-04).
//!
//! Sequence: 1s → 2s → 4s → 8s → 16s → 30s, then 30s forever (live radio is
//! expected to recover eventually; the user can always switch/stopping, which
//! cancels retries). The counter resets once playback succeeds.

/// Exponential backoff with a 30 s cap.
#[derive(Debug, Clone)]
pub struct Backoff {
    attempt: u32,
}

impl Backoff {
    /// Delay sequence in seconds (index = attempt-1, saturating).
    pub const SEQUENCE: [u64; 6] = [1, 2, 4, 8, 16, 30];

    pub fn new() -> Self {
        Self { attempt: 0 }
    }

    /// Number of attempts made so far (0 = fresh).
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Advance and return the next delay in seconds.
    pub fn next_delay_secs(&mut self) -> u64 {
        self.attempt = self.attempt.saturating_add(1);
        let idx = (self.attempt - 1) as usize;
        Self::SEQUENCE[idx.min(Self::SEQUENCE.len() - 1)]
    }

    /// Call after a successful playback session start.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_and_cap() {
        let mut b = Backoff::new();
        let delays: Vec<u64> = (0..9).map(|_| b.next_delay_secs()).collect();
        assert_eq!(delays, vec![1, 2, 4, 8, 16, 30, 30, 30, 30]);
        assert_eq!(b.attempt(), 9);
    }

    #[test]
    fn reset_restarts_sequence() {
        let mut b = Backoff::new();
        for _ in 0..5 {
            b.next_delay_secs();
        }
        b.reset();
        assert_eq!(b.attempt(), 0);
        assert_eq!(b.next_delay_secs(), 1);
    }

    #[test]
    fn attempt_saturates_without_overflow() {
        let mut b = Backoff::new();
        b.attempt = u32::MAX - 1; // near the ceiling
        b.next_delay_secs();
        b.next_delay_secs();
        assert_eq!(b.attempt(), u32::MAX);
        assert_eq!(b.next_delay_secs(), 30); // still capped, no panic
    }
}