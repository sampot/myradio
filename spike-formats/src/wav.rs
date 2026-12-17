//! Minimal 16-bit PCM WAV writer, for auditioning decoded output.

use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

pub struct WavWriter {
    file: File,
    data_bytes: u32,
}

impl WavWriter {
    /// Create a WAV file with a placeholder header; sizes are patched on drop.
    pub fn create(path: &Path, sample_rate: u32, channels: u16) -> io::Result<Self> {
        let file = File::create(path)?;
        let mut w = Self { file, data_bytes: 0 };
        w.write_header(sample_rate, channels)?;
        Ok(w)
    }

    fn write_header(&mut self, sample_rate: u32, channels: u16) -> io::Result<()> {
        let byte_rate = sample_rate * u32::from(channels) * 2;
        let block_align = u32::from(channels) * 2;
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // patched on drop
        h.extend_from_slice(b"WAVE");
        h.extend_from_slice(b"fmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes()); // PCM
        h.extend_from_slice(&channels.to_le_bytes());
        h.extend_from_slice(&sample_rate.to_le_bytes());
        h.extend_from_slice(&byte_rate.to_le_bytes());
        h.extend_from_slice(&(block_align as u16).to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        h.extend_from_slice(b"data");
        h.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // patched on drop
        self.file.write_all(&h)?;
        Ok(())
    }

    /// Append interleaved f32 samples (clamped to [-1, 1]) as 16-bit PCM.
    pub fn write(&mut self, samples_f32: &[f32]) -> io::Result<()> {
        let mut buf = Vec::with_capacity(samples_f32.len() * 2);
        for &s in samples_f32 {
            let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            buf.extend_from_slice(&v.to_le_bytes());
        }
        self.file.write_all(&buf)?;
        self.data_bytes = self.data_bytes.saturating_add(buf.len() as u32);
        Ok(())
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        let _ = patch_u32(&mut self.file, 4, 36 + self.data_bytes);
        let _ = patch_u32(&mut self.file, 40, self.data_bytes);
        let _ = self.file.flush();
    }
}

fn patch_u32(file: &mut File, offset: u64, value: u32) -> io::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(&value.to_le_bytes())
}
