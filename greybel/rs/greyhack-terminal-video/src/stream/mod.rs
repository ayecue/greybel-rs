mod connection;
mod rendition;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use connection::Connection;
use rendition::{Rendition, RenditionState};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};

use crate::{Frame, FrameRenderer};

/// Sends frames to a [`StreamServer`]; dropping it ends the streams after the last frame.
pub struct FrameFeed {
    sender: watch::Sender<Option<Arc<Frame>>>,
}

/// A local HTTP server with the terminal as a live stream: `/stream.mjpeg` (Motion JPEG, for browsers, VLC and
/// OBS), `/stream.y4m` (YUV4MPEG2 at a fixed rate, for VLC and ffmpeg), `/frame.png` (the latest frame) and `/`, a
/// page that shows the Motion JPEG stream. Stops when dropped.
pub struct StreamServer {
    address: SocketAddr,
    render: JoinHandle<()>,
    accept: JoinHandle<JoinSet<()>>,
}

impl FrameFeed {
    pub fn publish(&self, frame: Frame) {
        self.sender.send_replace(Some(Arc::new(frame)));
    }
}

impl StreamServer {
    /// Listens on 127.0.0.1 at `port`, or a free port when it is 0.
    pub async fn start(renderer: FrameRenderer, port: u16) -> std::io::Result<(Self, FrameFeed)> {
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let address = listener.local_addr()?;
        let (sender, frames) = watch::channel(None);
        let blank = Rendition::render(renderer, &[]).await;
        let (renditions, mut rendition) = watch::channel(RenditionState {
            rendition: Arc::new(blank),
            is_final: false,
        });
        let render = tokio::spawn(Rendition::follow(renderer, frames, renditions));
        let accept = tokio::spawn(async move {
            let mut connections = JoinSet::new();

            while !rendition.borrow().is_final {
                tokio::select! {
                    accepted = listener.accept() => match accepted {
                        Ok((stream, _)) => {
                            connections.spawn(Connection::new(stream, rendition.clone()).serve());
                        }
                        Err(_) => break,
                    },
                    changed = rendition.changed() => if changed.is_err() {
                        break;
                    },
                    Some(_) = connections.join_next(), if !connections.is_empty() => {}
                }
            }

            connections
        });

        Ok((
            Self {
                address,
                render,
                accept,
            },
            FrameFeed { sender },
        ))
    }

    /// After the feed was dropped: waits until the last frame is drawn and each stream sent it, at most `timeout`.
    pub async fn finish(mut self, timeout: Duration) {
        let drain = async {
            let _ = (&mut self.render).await;

            if let Ok(mut connections) = (&mut self.accept).await {
                while connections.join_next().await.is_some() {}
            }
        };
        let _ = tokio::time::timeout(timeout, drain).await;
    }

    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for StreamServer {
    fn drop(&mut self) {
        self.render.abort();
        self.accept.abort();
    }
}
