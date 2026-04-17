//! Lightweight frame encoder.
//!
//! **MVP strategy**: We skip full H.264 for the initial build to avoid the
//! heavy FFmpeg C dependency.  Instead we use a two-tier approach:
//!
//!  1. **Fast LZ4 compression** of raw BGRA frames – gives ~3-5x compression
//!     at near-zero CPU cost.  Good enough for USB (480 Mbps USB 2.0,
//!     5 Gbps USB 3.x) and local-network links.
//!
//!  2. **Frame diffing** – XOR current frame with previous frame, then
//!     compress.  Identical regions become zeros which compress extremely
//!     well, often achieving 10-50x ratios on typical desktop content.
//!
//! This keeps the build simple (pure Rust, no system deps) while still
//! hitting <100 ms latency at 30 FPS over USB.
//!
//! A future iteration will add H.264 via `ffmpeg-next` behind a feature flag.

use anyhow::Result;

pub struct FrameEncoder {
    prev_frame: Option<Vec<u8>>,
    /// Reusable diff buffer to avoid allocations.
    diff_buf: Vec<u8>,
}

impl FrameEncoder {
    pub fn new() -> Self {
        Self {
            prev_frame: None,
            diff_buf: Vec::new(),
        }
    }

    /// Encode a raw BGRA frame.  Returns compressed bytes.
    /// `is_keyframe` is set to `true` when no diffing was applied (client
    /// must treat the payload as a full frame).
    pub fn encode(&mut self, raw: &[u8]) -> Result<(Vec<u8>, bool)> {
        let (to_compress, is_keyframe) = match &self.prev_frame {
            Some(prev) if prev.len() == raw.len() => {
                // XOR diff
                self.diff_buf.resize(raw.len(), 0);
                xor_frames(prev, raw, &mut self.diff_buf);
                (&self.diff_buf as &[u8], false)
            }
            _ => {
                // No previous frame or size changed – send full keyframe
                (raw, true)
            }
        };

        // LZ4 compress
        let compressed = lz4_flex::compress_prepend_size(to_compress);

        // Store current frame for next diff
        if self.prev_frame.as_ref().map_or(true, |p| p.len() != raw.len()) {
            self.prev_frame = Some(raw.to_vec());
        } else {
            self.prev_frame.as_mut().unwrap().copy_from_slice(raw);
        }

        Ok((compressed, is_keyframe))
    }
}

/// XOR two equal-length buffers.  Identical pixels → 0x00 (great for compression).
fn xor_frames(a: &[u8], b: &[u8], out: &mut [u8]) {
    // Process 8 bytes at a time for speed
    let chunks = a.len() / 8;
    let a64 = unsafe { std::slice::from_raw_parts(a.as_ptr() as *const u64, chunks) };
    let b64 = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u64, chunks) };
    let o64 = unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr() as *mut u64, chunks) };
    for i in 0..chunks {
        o64[i] = a64[i] ^ b64[i];
    }
    // Remainder
    for i in (chunks * 8)..a.len() {
        out[i] = a[i] ^ b[i];
    }
}
