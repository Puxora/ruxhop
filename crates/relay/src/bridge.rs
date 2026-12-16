//! Bounded queues apply backpressure without blocking the Iroh routing actor.
use std::{
    pin::Pin,
    task::{Context, Poll},
};

use anyhow::{Result, bail};
use axum::extract::ws::{Message, WebSocket};
use bytes::Bytes;
use futures_channel::mpsc::{self, Receiver, Sender};
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use iroh_relay::{ExportKeyingMaterial, protos::streams::StreamError};

use crate::{Group, Node};

pub struct Pipe {
    inbound: Receiver<Bytes>,
    outbound: Sender<Bytes>,
}

pub struct Bridge {
    inbound: Sender<Bytes>,
    outbound: Receiver<Bytes>,
}

pub fn pair() -> (Pipe, Bridge) {
    let (tx, inbound) = mpsc::channel(1);
    let (outbound, rx) = mpsc::channel(1);
    (
        Pipe { inbound, outbound },
        Bridge {
            inbound: tx,
            outbound: rx,
        },
    )
}

impl ExportKeyingMaterial for Pipe {
    fn export_keying_material<T: AsMut<[u8]>>(
        &self,
        _: T,
        _: &[u8],
        _: Option<&[u8]>,
    ) -> Option<T> {
        // TLS is terminated by the owner's proxy. Always challenge the peer.
        None
    }
}

impl Stream for Pipe {
    type Item = Result<Bytes, StreamError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inbound).poll_next(cx).map(|v| v.map(Ok))
    }
}

impl Sink<Bytes> for Pipe {
    type Error = StreamError;

    fn poll_ready(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Pin::new(&mut self.outbound)
            .poll_ready(cx)
            .map_err(StreamError::from_std)
    }

    fn start_send(mut self: Pin<&mut Self>, data: Bytes) -> Result<(), Self::Error> {
        Pin::new(&mut self.outbound)
            .start_send(data)
            .map_err(StreamError::from_std)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Pin::new(&mut self.outbound)
            .poll_flush(cx)
            .map_err(StreamError::from_std)
    }

    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Pin::new(&mut self.outbound)
            .poll_close(cx)
            .map_err(StreamError::from_std)
    }
}

impl Bridge {
    pub async fn run(
        self,
        socket: WebSocket,
        node: &Node,
        group: &std::sync::OnceLock<std::sync::Arc<Group>>,
    ) -> Result<()> {
        let (mut sink, mut stream) = socket.split();
        let Self {
            mut inbound,
            mut outbound,
        } = self;
        let receive = async {
            while let Some(frame) = stream.next().await {
                match frame? {
                    Message::Binary(data) => {
                        if let Some(account) = group.get() {
                            node.upload.pace(&account.upload, data.len()).await;
                        }
                        inbound.send(data).await?;
                    }
                    Message::Close(_) => break,
                    Message::Text(_) => bail!("binary frames required"),
                    _ => {}
                }
            }
            Ok(())
        };
        let send = async {
            while let Some(data) = outbound.next().await {
                if let Some(account) = group.get() {
                    node.download.pace(&account.download, data.len()).await;
                    node.quota.charge(data.len()).await?;
                }
                sink.send(Message::Binary(data)).await?;
            }
            Ok(())
        };
        tokio::select! { result = receive => result, result = send => result }
    }
}
