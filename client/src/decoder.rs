//! Frame decoder – reverses the host encoder.
//!
//! Handles LZ4 decompression and XOR diff reconstruction.

pub struct FrameDecoder {
    /// Previous fully-reconstructed frame (for diff mode).
    prev_frame: Option<Vec<u8>>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self { prev_frame: None }
    }

    /// Decode a received payload.
    /// `is_keyframe`: if true, the decompressed data is a complete frame.
    /// If false, decompressed data is XOR-diff against the previous frame.
    pub fn decode(&mut self, compressed: &[u8], is_keyframe: bool) -> anyhow::Result<Vec<u8>> {
        let decompressed = lz4_flex::decompress_size_prepended(compressed)
            .map_err(|e| anyhow::anyhow!("LZ4 decompress failed: {e}"))?;

        if is_keyframe {
            self.prev_frame = Some(decompressed.clone());
            Ok(decompressed)
        } else {
            let prev = self
                .prev_frame
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("diff frame received before keyframe"))?;

            if prev.len() != decompressed.len() {
                anyhow::bail!(
                    "diff size mismatch: prev={} diff={}",
                    prev.len(),
                    decompressed.len()
                );
            }

            // XOR reconstruct
            let mut frame = vec![0u8; prev.len()];
            xor_buffers(prev, &decompressed, &mut frame);

            self.prev_frame = Some(frame.clone());
            Ok(frame)
        }
    }
}

fn xor_buffers(a: &[u8], b: &[u8], out: &mut [u8]) {
    let chunks = a.len() / 8;
    let a64 = unsafe { std::slice::from_raw_parts(a.as_ptr() as *const u64, chunks) };
    let b64 = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u64, chunks) };
    let o64 = unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr() as *mut u64, chunks) };
    for i in 0..chunks {
        o64[i] = a64[i] ^ b64[i];
    }
    for i in (chunks * 8)..a.len() {
        out[i] = a[i] ^ b[i];
    }
}
