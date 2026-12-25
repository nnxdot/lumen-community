//! A joined stream as an ordinary byte stream.

use std::{
    io,
    pin::Pin,
    task::{Context, Poll, ready},
};

use futures_util::{Sink, Stream};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_tungstenite::tungstenite::{self, Bytes, Message};

use crate::{
    Error,
    conn::{FRAME_MAX, Ws, close_error},
};

/// One joined stream through the relay: what one side writes the other reads, in order and unchanged.
///
/// Each write goes out as one binary frame of at most 64 KB. A close by the other side reads as the end of the
/// stream; a close by the relay over a limit reads as an error whose inner error is this crate's [`Error`]
/// (`io::Error::get_ref` then `downcast_ref::<lumen_relay_link::Error>()`).
pub struct RelayStream {
    ws: Ws,
    pending: Bytes,
    eof: bool,
    /// A write whose frame is handed to the WebSocket but not yet all on the socket: its bytes.
    unflushed: Option<Bytes>,
}

impl std::fmt::Debug for RelayStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RelayStream")
    }
}

impl RelayStream {
    pub(crate) fn new(ws: Ws) -> RelayStream {
        RelayStream { ws, pending: Bytes::new(), eof: false, unflushed: None }
    }
}

fn ws_err(e: tungstenite::Error) -> io::Error {
    match e {
        tungstenite::Error::Io(e) => e,
        e => io::Error::new(io::ErrorKind::ConnectionAborted, e),
    }
}

impl AsyncRead for RelayStream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            if !this.pending.is_empty() {
                let n = this.pending.len().min(buf.remaining());
                buf.put_slice(&this.pending.split_to(n));
                return Poll::Ready(Ok(()));
            }
            if this.eof {
                return Poll::Ready(Ok(()));
            }
            match ready!(Pin::new(&mut this.ws).poll_next(cx)) {
                Some(Ok(Message::Binary(b))) => this.pending = b,
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Text(_))) => {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        Error::Protocol("a text frame on a joined stream".into()),
                    )));
                }
                Some(Ok(Message::Close(frame))) => {
                    this.eof = true;
                    match frame {
                        // The other side closed or went away, or the relay is stopping: the end of the stream.
                        None => {}
                        Some(f) if matches!(u16::from(f.code), 1000 | 1001 | 1005) => {}
                        Some(f) => return Poll::Ready(Err(close_error(Some(f)).into())),
                    }
                }
                Some(Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed)) | None => {
                    this.eof = true;
                }
                Some(Err(e)) => return Poll::Ready(Err(ws_err(e))),
            }
        }
    }
}

impl AsyncWrite for RelayStream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        // A write is done when its frame is on the socket, as with a TcpStream. Otherwise a frame the socket could not
        // take at once waits in the WebSocket's buffer until the next write or flush, and a last write with no flush
        // after it never arrives (seen on Windows, whose loopback buffers are small).
        // A Pending write is called again with the same bytes (AsyncWrite's contract): those were sent already, so
        // the call only waits for them to be on the socket. Other bytes are a new write.
        if let Some(sent) = &this.unflushed {
            if buf.starts_with(sent) {
                let n = sent.len();
                ready!(Pin::new(&mut this.ws).poll_flush(cx)).map_err(ws_err)?;
                this.unflushed = None;
                return Poll::Ready(Ok(n));
            }
            this.unflushed = None;
        }
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        ready!(Pin::new(&mut this.ws).poll_ready(cx)).map_err(ws_err)?;
        let frame = Bytes::copy_from_slice(&buf[..buf.len().min(FRAME_MAX)]);
        let n = frame.len();
        Pin::new(&mut this.ws).start_send(Message::Binary(frame.clone())).map_err(ws_err)?;
        match Pin::new(&mut this.ws).poll_flush(cx) {
            Poll::Ready(r) => Poll::Ready(r.map(|()| n).map_err(ws_err)),
            Poll::Pending => {
                this.unflushed = Some(frame);
                Poll::Pending
            }
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().ws).poll_flush(cx).map_err(ws_err)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match ready!(Pin::new(&mut self.get_mut().ws).poll_close(cx)) {
            Ok(()) | Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                Poll::Ready(Ok(()))
            }
            Err(e) => Poll::Ready(Err(ws_err(e))),
        }
    }
}
