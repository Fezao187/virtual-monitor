//! SDL2-based renderer.
//!
//! Runs the network receive loop on a background thread and
//! presents decoded frames via an SDL2 streaming texture.

use crate::decoder::FrameDecoder;
use anyhow::{Context, Result};
use bytes::BytesMut;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::PixelFormatEnum;
use sdl2::rect::Rect;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::time::Duration;
use vm_shared::protocol::{self, FrameHeader, MessageType, FRAME_HEADER_SIZE};

/// A decoded frame ready for rendering.
struct DecodedFrame {
    width: u32,
    height: u32,
    /// BGRA pixel data.
    pixels: Vec<u8>,
}

pub fn run(host_addr: &str) -> Result<()> {
    // -----------------------------------------------------------------------
    // Network connection (blocking TCP – runs on its own thread)
    // -----------------------------------------------------------------------
    let mut stream =
        TcpStream::connect(host_addr).context("failed to connect to host")?;
    stream.set_nodelay(true)?;
    log::info!("Connected to host at {host_addr}");

    let (frame_tx, frame_rx) = mpsc::sync_channel::<DecodedFrame>(2);

    // -----------------------------------------------------------------------
    // Receive thread
    // -----------------------------------------------------------------------
    std::thread::spawn(move || {
        if let Err(e) = receive_loop(&mut stream, frame_tx) {
            log::error!("receive loop error: {e:#}");
        }
    });

    // -----------------------------------------------------------------------
    // SDL2 render loop (must run on main thread)
    // -----------------------------------------------------------------------
    let sdl = sdl2::init().map_err(|e| anyhow::anyhow!("{e}"))?;
    let video = sdl.video().map_err(|e| anyhow::anyhow!("{e}"))?;

    // Start with a reasonable default; we'll resize on first frame.
    let window = video
        .window("Virtual Monitor", 1280, 720)
        .position_centered()
        .resizable()
        .borderless()
        .build()
        .context("failed to create window")?;

    let mut canvas = window
        .into_canvas()
        .accelerated()
        .present_vsync()
        .build()
        .context("failed to create canvas")?;

    let texture_creator = canvas.texture_creator();
    let mut texture: Option<sdl2::render::Texture> = None;
    let mut tex_w: u32 = 0;
    let mut tex_h: u32 = 0;

    let mut event_pump = sdl.event_pump().map_err(|e| anyhow::anyhow!("{e}"))?;

    'mainloop: loop {
        // Handle SDL events
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'mainloop,
                Event::KeyDown {
                    keycode: Some(Keycode::F),
                    ..
                } => {
                    // Toggle fullscreen
                    use sdl2::video::FullscreenType;
                    let fs = canvas.window().fullscreen_state();
                    let new_fs = if fs == FullscreenType::Off {
                        FullscreenType::Desktop
                    } else {
                        FullscreenType::Off
                    };
                    canvas
                        .window_mut()
                        .set_fullscreen(new_fs)
                        .ok();
                }
                _ => {}
            }
        }

        // Try to receive a new frame (non-blocking)
        if let Ok(frame) = frame_rx.try_recv() {
            // Recreate texture if dimensions changed
            if texture.is_none() || frame.width != tex_w || frame.height != tex_h {
                tex_w = frame.width;
                tex_h = frame.height;
                texture = Some(
                    texture_creator
                        .create_texture_streaming(PixelFormatEnum::ARGB8888, tex_w, tex_h)
                        .context("failed to create texture")?,
                );
                log::info!("Texture created: {tex_w}x{tex_h}");
            }

            if let Some(ref mut tex) = texture {
                let pitch = tex_w as usize * 4;
                tex.update(None, &frame.pixels, pitch)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
            }
        }

        // Render
        canvas.clear();
        if let Some(ref tex) = texture {
            // Maintain aspect ratio
            let (win_w, win_h) = canvas.output_size().unwrap_or((1280, 720));
            let dst = fit_rect(tex_w, tex_h, win_w, win_h);
            canvas
                .copy(tex, None, Some(dst))
                .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        canvas.present();

        // Small sleep to avoid busy-looping when no frames arrive
        std::thread::sleep(Duration::from_millis(1));
    }

    Ok(())
}

/// Receive frames from the TCP stream, decode, and send to render thread.
fn receive_loop(
    stream: &mut TcpStream,
    tx: mpsc::SyncSender<DecodedFrame>,
) -> Result<()> {
    let mut buf = BytesMut::with_capacity(4 * 1024 * 1024);
    let mut decoder = FrameDecoder::new();
    let mut read_buf = [0u8; 256 * 1024];

    loop {
        // Read from socket
        let n = stream.read(&mut read_buf)?;
        if n == 0 {
            log::info!("Host disconnected");
            return Ok(());
        }
        buf.extend_from_slice(&read_buf[..n]);

        // Try to decode complete messages
        while let Some((msg_type, body)) = protocol::decode_message(&mut buf)? {
            match msg_type {
                MessageType::VideoFrame => {
                    if body.len() < FRAME_HEADER_SIZE + 1 {
                        log::warn!("video frame too small, skipping");
                        continue;
                    }
                    let mut cursor = &body[..];
                    let header = FrameHeader::decode(&mut cursor)?;
                    let is_keyframe = body[FRAME_HEADER_SIZE] != 0;
                    let compressed = &body[FRAME_HEADER_SIZE + 1..];

                    let pixels = decoder.decode(compressed, is_keyframe)?;

                    // Drop frame if renderer is behind (back-pressure)
                    let _ = tx.try_send(DecodedFrame {
                        width: header.width,
                        height: header.height,
                        pixels,
                    });
                }
                MessageType::Control => {
                    let json = std::str::from_utf8(&body).unwrap_or("<invalid>");
                    log::info!("Control message: {json}");
                }
                MessageType::InputEvent => {
                    // Not implemented yet
                }
            }
        }
    }
}

/// Calculate a destination rect that fits `src` into `dst` keeping aspect ratio.
fn fit_rect(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Rect {
    let scale_x = dst_w as f64 / src_w as f64;
    let scale_y = dst_h as f64 / src_h as f64;
    let scale = scale_x.min(scale_y);
    let w = (src_w as f64 * scale) as u32;
    let h = (src_h as f64 * scale) as u32;
    let x = ((dst_w - w) / 2) as i32;
    let y = ((dst_h - h) / 2) as i32;
    Rect::new(x, y, w, h)
}
