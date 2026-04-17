//! Platform-abstracted screen capture.
//!
//! Uses the `scrap` crate which wraps:
//!   - DXGI Desktop Duplication on Windows
//!   - CGDisplay on macOS
//!
//! Frames are returned as raw BGRA byte buffers.

use anyhow::{Context, Result};
use scrap::{Capturer, Display};
use std::io::ErrorKind;

/// On macOS, request screen-capture permission from the user.
/// This triggers the system permission dialog if access has not yet been granted.
#[cfg(target_os = "macos")]
fn request_screen_capture_permission() -> bool {
    extern "C" {
        fn CGRequestScreenCaptureAccess() -> bool;
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    unsafe {
        if CGPreflightScreenCaptureAccess() {
            return true;
        }
        log::info!("Requesting screen capture permission...");
        let granted = CGRequestScreenCaptureAccess();
        if !granted {
            log::warn!(
                "Screen capture permission was denied. \
                 Please enable it in System Settings > Privacy & Security > Screen Recording, \
                 then restart the app."
            );
        }
        granted
    }
}

#[cfg(not(target_os = "macos"))]
fn request_screen_capture_permission() -> bool {
    true
}

pub struct ScreenCapture {
    capturer: Capturer,
    width: u32,
    height: u32,
}

impl ScreenCapture {
    /// Create a capturer for the primary display.
    pub fn new() -> Result<Self> {
        request_screen_capture_permission();
        let display = Display::primary().context("failed to get primary display")?;
        let w = display.width() as u32;
        let h = display.height() as u32;
        let capturer = Capturer::new(display).context("failed to create capturer")?;
        log::info!("Screen capture initialised: {w}x{h}");
        Ok(Self {
            capturer,
            width: w,
            height: h,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Capture a single frame.  Returns `None` if the frame hasn't changed
    /// since the last capture (the OS returns WouldBlock).
    pub fn capture_frame(&mut self) -> Result<Option<Vec<u8>>> {
        match self.capturer.frame() {
            Ok(frame) => {
                // `frame` is a &[u8] in BGRA layout with possible stride padding.
                // Copy it out so we own the data and release the OS
                // surface as fast as possible.
                Ok(Some(frame.to_vec()))
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                // No new frame yet – this is normal.
                Ok(None)
            }
            Err(e) => Err(e).context("screen capture failed"),
        }
    }

    /// Stride (bytes per row) – scrap may pad rows.
    #[allow(dead_code)]
    pub fn stride(&self) -> usize {
        // scrap guarantees stride = width * 4 on most platforms,
        // but we compute from capturer internals when available.
        // Safe fallback:
        self.width as usize * 4
    }
}

/// Cheap BGRA→RGBA in-place conversion.
#[allow(dead_code)]
pub fn bgra_to_rgba(data: &mut [u8]) {
    for chunk in data.chunks_exact_mut(4) {
        chunk.swap(0, 2); // B ↔ R
    }
}

/// Down-scale a BGRA frame by a simple nearest-neighbour algorithm.
/// Returns (new_width, new_height, scaled_data).
pub fn scale_frame(data: &[u8], src_w: u32, src_h: u32, scale: f64) -> (u32, u32, Vec<u8>) {
    if (scale - 1.0).abs() < f64::EPSILON {
        return (src_w, src_h, data.to_vec());
    }
    let dst_w = ((src_w as f64) * scale).max(1.0) as u32;
    let dst_h = ((src_h as f64) * scale).max(1.0) as u32;
    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];

    for y in 0..dst_h {
        let sy = ((y as f64) / scale) as u32;
        let sy = sy.min(src_h - 1);
        for x in 0..dst_w {
            let sx = ((x as f64) / scale) as u32;
            let sx = sx.min(src_w - 1);
            let si = (sy * src_w + sx) as usize * 4;
            let di = (y * dst_w + x) as usize * 4;
            out[di..di + 4].copy_from_slice(&data[si..si + 4]);
        }
    }
    (dst_w, dst_h, out)
}
