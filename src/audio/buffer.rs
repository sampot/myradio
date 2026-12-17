//! Bounded f32 sample buffer between the decode thread (producer) and the
//! cpal audio callback (consumer).
//!
// `dropped()` is surfaced by diagnostics (M2); allow until then.
#![allow(dead_code)]
//!
//! Live-radio policy: when the buffer exceeds its capacity the oldest samples
//! are dropped (latency stays bounded; a dropped sample is inaudible in practice).

use std::collections::VecDeque;
use std::sync::Mutex;

pub struct AudioBuffer {
    inner: Mutex<Inner>,
}

struct Inner {
    q: VecDeque<f32>,
    cap: usize,
    dropped: u64,
}

impl AudioBuffer {
    /// Create a buffer holding at most `cap_samples` interleaved f32 samples.
    pub fn new(cap_samples: usize) -> Self {
        Self { inner: Mutex::new(Inner { q: VecDeque::new(), cap: cap_samples, dropped: 0 }) }
    }

    /// Push interleaved samples; drops oldest samples when over capacity.
    pub fn push(&self, samples: &[f32]) {
        let mut inner = self.inner.lock().unwrap();
        for &s in samples {
            if inner.q.len() >= inner.cap {
                inner.q.pop_front();
                inner.dropped += 1;
            }
            inner.q.push_back(s);
        }
    }

    /// Copy up to `out.len()` samples into `out`, zero-filling the remainder.
    /// Returns the number of samples that were actually available.
    pub fn pull(&self, out: &mut [f32]) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let n = out.len().min(inner.q.len());
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = if i < n { inner.q.pop_front().unwrap_or(0.0) } else { 0.0 };
        }
        n
    }

    /// Current number of buffered samples.
    pub fn filled(&self) -> usize {
        self.inner.lock().unwrap().q.len()
    }

    /// Total capacity in samples (水位節流用,AU-008.F3)。
    pub fn capacity(&self) -> usize {
        self.inner.lock().unwrap().cap
    }

    /// Total samples dropped due to overflow.
    pub fn dropped(&self) -> u64 {
        self.inner.lock().unwrap().dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let b = AudioBuffer::new(16);
        b.push(&[1.0, 2.0, 3.0]);
        let mut out = [0.0f32; 5];
        let n = b.pull(&mut out);
        assert_eq!(n, 3);
        assert_eq!(&out[..3], &[1.0, 2.0, 3.0]);
        assert_eq!(out[4], 0.0); // zero-filled
    }

    #[test]
    fn drops_oldest_when_full() {
        let b = AudioBuffer::new(4);
        b.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(b.filled(), 4);
        assert_eq!(b.dropped(), 2);
        let mut out = [0.0f32; 4];
        b.pull(&mut out);
        assert_eq!(out, [3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn pull_empty_zero_fills() {
        let b = AudioBuffer::new(8);
        let mut out = [9.0f32; 4];
        let n = b.pull(&mut out);
        assert_eq!(n, 0);
        assert_eq!(out, [0.0; 4]);
    }
}
