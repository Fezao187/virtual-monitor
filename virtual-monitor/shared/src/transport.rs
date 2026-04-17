//! Abstract transport layer.
//!
//! The [`Transport`] trait defines async read/write over any byte stream.
//! Concrete implementations:
//!   - [`TcpTransport`] – works over normal TCP *or* USB-tethered TCP
//!     (USB tethering exposes a network interface, so TCP "just works").
//!
//! The abstraction exists so we can later drop in a raw-USB or Wi-Fi
//! transport without touching the streaming logic.

use anyhow::Result;
use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

// ---------------------------------------------------------------------------
// Trait
// ---------------------------------------------------------------------------

#[async_trait::async_trait]
pub trait Transport: Send + Sync {
    /// Send raw bytes.  Implementations must flush.
    async fn send(&mut self, data: &[u8]) -> Result<()>;
    /// Read up to `buf.capacity()` bytes, appending to `buf`.
    /// Returns number of bytes read (0 = EOF).
    async fn recv(&mut self, buf: &mut BytesMut) -> Result<usize>;
}

// ---------------------------------------------------------------------------
// TCP implementation
// ---------------------------------------------------------------------------

pub struct TcpTransport {
    stream: TcpStream,
}

impl TcpTransport {
    /// Connect to a remote host:port (client side).
    pub async fn connect(addr: &str) -> Result<Self> {
        let stream = TcpStream::connect(addr).await?;
        stream.set_nodelay(true)?;
        log::info!("TCP connected to {addr}");
        Ok(Self { stream })
    }

    /// Listen on `addr` and accept exactly one connection (host side, MVP).
    pub async fn accept(addr: &str) -> Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        log::info!("TCP listening on {addr}");
        let (stream, peer) = listener.accept().await?;
        stream.set_nodelay(true)?;
        log::info!("TCP accepted connection from {peer}");
        Ok(Self { stream })
    }

    pub fn from_stream(stream: TcpStream) -> Self {
        let _ = stream.set_nodelay(true);
        Self { stream }
    }
}

#[async_trait::async_trait]
impl Transport for TcpTransport {
    async fn send(&mut self, data: &[u8]) -> Result<()> {
        self.stream.write_all(data).await?;
        self.stream.flush().await?;
        Ok(())
    }

    async fn recv(&mut self, buf: &mut BytesMut) -> Result<usize> {
        // Ensure we have room
        if buf.capacity() - buf.len() < 65536 {
            buf.reserve(65536);
        }
        let n = self.stream.read_buf(buf).await?;
        Ok(n)
    }
}
