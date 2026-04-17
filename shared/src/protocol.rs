use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Wire format
// ---------------------------------------------------------------------------
// Every message on the wire:
//   [4 bytes] total payload length (big-endian u32, excludes this header)
//   [1 byte ] message type tag
//   [N bytes] body (interpretation depends on tag)
// ---------------------------------------------------------------------------

/// Identifies the type of frame on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MessageType {
    /// Host → Client: raw or encoded video frame data.
    VideoFrame = 1,
    /// Bi-directional: JSON-encoded control / negotiation message.
    Control = 2,
    /// Client → Host: input event (mouse / keyboard).
    InputEvent = 3,
}

impl TryFrom<u8> for MessageType {
    type Error = anyhow::Error;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            1 => Ok(Self::VideoFrame),
            2 => Ok(Self::Control),
            3 => Ok(Self::InputEvent),
            _ => Err(anyhow::anyhow!("unknown message type: {v}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Video frame header  (prepended to the encoded pixel data)
// ---------------------------------------------------------------------------
/// Fixed-size header that precedes every video frame payload.
/// Layout (24 bytes, all big-endian):
///   [8] timestamp_us  – capture timestamp in microseconds
///   [4] width
///   [4] height
///   [4] format        – FrameFormat as u32
///   [4] data_len      – length of the following pixel / encoded data
#[derive(Debug, Clone, Copy)]
pub struct FrameHeader {
    pub timestamp_us: u64,
    pub width: u32,
    pub height: u32,
    pub format: FrameFormat,
    pub data_len: u32,
}

pub const FRAME_HEADER_SIZE: usize = 24;

impl FrameHeader {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u64(self.timestamp_us);
        buf.put_u32(self.width);
        buf.put_u32(self.height);
        buf.put_u32(self.format as u32);
        buf.put_u32(self.data_len);
    }

    pub fn decode(buf: &mut impl Buf) -> anyhow::Result<Self> {
        if buf.remaining() < FRAME_HEADER_SIZE {
            anyhow::bail!("not enough bytes for FrameHeader");
        }
        Ok(Self {
            timestamp_us: buf.get_u64(),
            width: buf.get_u32(),
            height: buf.get_u32(),
            format: FrameFormat::try_from(buf.get_u32())?,
            data_len: buf.get_u32(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum FrameFormat {
    /// Raw BGRA pixels (as captured by scrap / DXGI).
    Bgra = 0,
    /// Raw RGBA pixels.
    Rgba = 1,
    /// H.264 Annex-B encoded NAL units.
    H264 = 10,
}

impl TryFrom<u32> for FrameFormat {
    type Error = anyhow::Error;
    fn try_from(v: u32) -> Result<Self, Self::Error> {
        match v {
            0 => Ok(Self::Bgra),
            1 => Ok(Self::Rgba),
            10 => Ok(Self::H264),
            _ => Err(anyhow::anyhow!("unknown frame format: {v}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Control messages (JSON-encoded body when MessageType::Control)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ControlMessage {
    /// Host announces its capabilities / current settings.
    #[serde(rename = "hello")]
    Hello {
        width: u32,
        height: u32,
        fps: u32,
        format: String, // "bgra" | "h264"
    },
    /// Client acknowledges and may request changes.
    #[serde(rename = "ack")]
    Ack,
    /// Either side requests parameter change.
    #[serde(rename = "configure")]
    Configure {
        #[serde(skip_serializing_if = "Option::is_none")]
        width: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        height: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        fps: Option<u32>,
    },
    /// Graceful shutdown.
    #[serde(rename = "bye")]
    Bye,
}

// ---------------------------------------------------------------------------
// Codec helpers – encode / decode a full wire message
// ---------------------------------------------------------------------------

/// Encode a complete wire message into `buf`.
pub fn encode_message(msg_type: MessageType, body: &[u8], buf: &mut BytesMut) {
    let payload_len = 1 + body.len(); // tag + body
    buf.put_u32(payload_len as u32);
    buf.put_u8(msg_type as u8);
    buf.put_slice(body);
}

/// Try to decode one complete message from `buf`.
/// Returns `None` if not enough data is available yet (non-destructive).
/// On success, consumes the bytes from `buf`.
pub fn decode_message(buf: &mut BytesMut) -> anyhow::Result<Option<(MessageType, Bytes)>> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let payload_len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    let total = 4 + payload_len;
    if buf.len() < total {
        return Ok(None); // need more data
    }
    buf.advance(4); // consume length header
    let tag = buf[0];
    buf.advance(1);
    let body = buf.split_to(payload_len - 1).freeze();
    let msg_type = MessageType::try_from(tag)?;
    Ok(Some((msg_type, body)))
}
