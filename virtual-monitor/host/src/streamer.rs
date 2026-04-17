//! Main streaming loop: capture → encode → send.

use crate::capture::{self, ScreenCapture};
use crate::encoder::FrameEncoder;
use anyhow::Result;
use bytes::BytesMut;
use std::time::{Duration, Instant};
use vm_shared::protocol::{
    self, ControlMessage, FrameFormat, FrameHeader, MessageType,
};
use vm_shared::transport::{TcpTransport, Transport};

pub async fn run(listen_addr: &str, fps: u32, scale: f64) -> Result<()> {
    // Wait for client to connect
    let mut transport = TcpTransport::accept(listen_addr).await?;

    // Initialise capture
    let mut cap = ScreenCapture::new()?;
    let raw_w = cap.width();
    let raw_h = cap.height();

    // Compute scaled dimensions for the hello message
    let (send_w, send_h) = if (scale - 1.0).abs() < f64::EPSILON {
        (raw_w, raw_h)
    } else {
        (
            ((raw_w as f64) * scale).max(1.0) as u32,
            ((raw_h as f64) * scale).max(1.0) as u32,
        )
    };

    // Send hello
    let hello = ControlMessage::Hello {
        width: send_w,
        height: send_h,
        fps,
        format: "lz4-diff".into(),
    };
    let hello_json = serde_json::to_vec(&hello)?;
    let mut buf = BytesMut::new();
    protocol::encode_message(MessageType::Control, &hello_json, &mut buf);
    transport.send(&buf).await?;
    buf.clear();

    log::info!("Streaming {send_w}x{send_h} @ {fps} FPS");

    // Streaming loop
    let frame_interval = Duration::from_micros(1_000_000 / fps as u64);
    let mut encoder = FrameEncoder::new();
    let mut frame_count: u64 = 0;
    let start = Instant::now();
    let mut next_frame = Instant::now();

    loop {
        // Rate limiting – sleep until next frame slot
        let now = Instant::now();
        if now < next_frame {
            // Use std::thread::sleep for sub-ms precision (tokio sleep has ~1ms granularity)
            std::thread::sleep(next_frame - now);
        }
        next_frame += frame_interval;

        // Capture
        let raw = match cap.capture_frame()? {
            Some(data) => data,
            None => {
                // No new frame, skip
                continue;
            }
        };

        // Scale if needed
        let (fw, fh, frame_data) = capture::scale_frame(&raw, raw_w, raw_h, scale);

        // Encode (LZ4 + diff)
        let (compressed, is_keyframe) = encoder.encode(&frame_data)?;

        // Build wire message
        let ts = start.elapsed().as_micros() as u64;
        let format = if is_keyframe {
            FrameFormat::Bgra // keyframe = full BGRA
        } else {
            FrameFormat::Bgra // diff frame, but same pixel format after XOR undo
        };

        // We pack: [FrameHeader][1 byte keyframe flag][compressed data]
        buf.clear();
        let header = FrameHeader {
            timestamp_us: ts,
            width: fw,
            height: fh,
            format,
            data_len: compressed.len() as u32 + 1, // +1 for keyframe flag
        };
        let mut body = BytesMut::new();
        header.encode(&mut body);
        body.extend_from_slice(&[is_keyframe as u8]);
        body.extend_from_slice(&compressed);

        protocol::encode_message(MessageType::VideoFrame, &body, &mut buf);
        transport.send(&buf).await?;

        frame_count += 1;
        if frame_count % (fps as u64) == 0 {
            let elapsed = start.elapsed().as_secs_f64();
            log::info!(
                "frames={frame_count}  avg_fps={:.1}  last_size={:.1}KB",
                frame_count as f64 / elapsed,
                compressed.len() as f64 / 1024.0,
            );
        }
    }
}
