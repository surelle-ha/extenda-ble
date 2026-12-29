use crate::Client;
use anyhow::{Context, Result};
use extenda_core::{
    MAX_FRAME,
    bridge::{Command, Event, Profile},
};
use futures::{SinkExt, StreamExt};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio_tungstenite::{
    Connector,
    tungstenite::{Message, protocol::WebSocketConfig},
};
use uuid::Uuid;

type Response = oneshot::Sender<Result<Option<String>>>;
struct Request {
    command: Command,
    response: Response,
}
struct Inner {
    commands: mpsc::Sender<Request>,
    events: broadcast::Sender<Event>,
    alive: watch::Receiver<bool>,
    next_id: AtomicU64,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Inner {
    fn drop(&mut self) {
        self.task.abort();
    }
}
#[derive(Clone)]
pub struct Session(Arc<Inner>);
impl Session {
    pub async fn open(client: &Client, device: String) -> Result<(Self, Profile)> {
        let url = format!("{}/v3/bridge", client.endpoint)
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        let connector = if client.config.allow_insecure {
            None
        } else {
            let ca = client.config.ca_pem.as_bytes();
            let mut roots = rustls::RootCertStore::empty();
            for cert in rustls_pemfile::certs(&mut &*ca) {
                roots.add(cert?)?;
            }
            let certs = rustls_pemfile::certs(&mut client.config.certificate_pem.as_bytes())
                .collect::<std::io::Result<Vec<_>>>()?;
            let key = rustls_pemfile::private_key(&mut client.config.private_key_pem.as_bytes())?
                .context("client key missing")?;
            let tls = rustls::ClientConfig::builder_with_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_client_auth_cert(certs, key)?;
            Some(Connector::Rustls(Arc::new(tls)))
        };
        let ws_config = WebSocketConfig::default()
            .max_message_size(Some(MAX_FRAME))
            .max_frame_size(Some(MAX_FRAME));
        let (mut socket, _) = tokio::time::timeout(
            Duration::from_secs(12),
            tokio_tungstenite::connect_async_tls_with_config(
                url,
                Some(ws_config),
                false,
                connector,
            ),
        )
        .await??;
        let command = Command::Open { device };
        command.validate()?;
        socket
            .send(Message::Text(serde_json::to_string(&command)?.into()))
            .await?;
        let first = tokio::time::timeout(Duration::from_secs(15), socket.next())
            .await?
            .context("bridge closed before opening")??;
        let Event::Ready { profile } = serde_json::from_str::<Event>(first.to_text()?)? else {
            anyhow::bail!("Server could not open bridge: {}", first.to_text()?);
        };
        let (tx, mut rx) = mpsc::channel::<Request>(32);
        let (events, _) = broadcast::channel(256);
        let event_tx = events.clone();
        let (alive_tx, alive) = watch::channel(true);
        let task = tokio::spawn(async move {
            let mut pending: HashMap<u64, Response> = HashMap::new();
            let mut heartbeat = tokio::time::interval(Duration::from_secs(3));
            let mut received = tokio::time::Instant::now();
            let result: Result<()> = async {
                loop {
                    tokio::select! {
                        request = rx.recv() => {
                            let Some(request) = request else { return Ok(()); };
                            if pending.len() >= 64 { let _ = request.response.send(Err(anyhow::anyhow!("bridge queue full"))); continue; }
                            pending.insert(request.command.id().context("missing request id")?, request.response);
                            tokio::time::timeout(Duration::from_secs(3), socket.send(Message::Text(serde_json::to_string(&request.command)?.into()))).await??;
                        }
                        next = socket.next() => {
                            received = tokio::time::Instant::now();
                            match next.context("bridge socket closed")?? {
                                Message::Text(text) => {
                                    let event: Event = serde_json::from_str(&text)?;
                                    match event {
                                        Event::Reply { id, value, error } => { if let Some(tx) = pending.remove(&id) { let _ = tx.send(if let Some(error) = error { Err(anyhow::anyhow!(error)) } else { Ok(value) }); } }
                                        Event::Closed { error } => anyhow::bail!(error),
                                        event => { let _ = event_tx.send(event); }
                                    }
                                }
                                Message::Ping(value) => { socket.send(Message::Pong(value)).await?; }
                                Message::Pong(_) => {},
                                Message::Close(_) => anyhow::bail!("bridge closed by Server"),
                                _ => anyhow::bail!("unexpected bridge frame"),
                            }
                        }
                        _ = heartbeat.tick() => {
                            anyhow::ensure!(received.elapsed() < Duration::from_secs(15), "bridge heartbeat timed out");
                            pending.retain(|_, response| !response.is_closed());
                            tokio::time::timeout(Duration::from_secs(3), socket.send(Message::Ping(Vec::new().into()))).await??;
                        }
                    }
                }
            }.await;
            let reason = result
                .err()
                .map(|e| format!("{e:#}"))
                .unwrap_or_else(|| "bridge stopped".into());
            for (_, tx) in pending {
                let _ = tx.send(Err(anyhow::anyhow!(reason.clone())));
            }
            let _ = event_tx.send(Event::Closed { error: reason });
            let _ = alive_tx.send(false);
        });
        Ok((
            Self(Arc::new(Inner {
                commands: tx,
                events,
                alive,
                next_id: AtomicU64::new(1),
                task,
            })),
            profile,
        ))
    }
    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.0.events.subscribe()
    }
    pub async fn closed(&self) {
        let mut alive = self.0.alive.clone();
        while *alive.borrow_and_update() {
            if alive.changed().await.is_err() {
                break;
            }
        }
    }
    pub async fn read(&self, service: Uuid, characteristic: Uuid) -> Result<Vec<u8>> {
        let value = self
            .request(Command::Read {
                id: self.id(),
                service,
                characteristic,
            })
            .await?
            .context("read value missing")?;
        Ok(hex::decode(value)?)
    }
    pub async fn write(
        &self,
        service: Uuid,
        characteristic: Uuid,
        value: &[u8],
        with_response: bool,
    ) -> Result<()> {
        self.request(Command::Write {
            id: self.id(),
            service,
            characteristic,
            value: hex::encode(value),
            with_response,
        })
        .await?;
        Ok(())
    }
    pub async fn subscribe(
        &self,
        service: Uuid,
        characteristic: Uuid,
        enabled: bool,
    ) -> Result<()> {
        self.request(Command::Subscribe {
            id: self.id(),
            service,
            characteristic,
            enabled,
        })
        .await?;
        Ok(())
    }
    fn id(&self) -> u64 {
        self.0.next_id.fetch_add(1, Ordering::Relaxed)
    }
    async fn request(&self, command: Command) -> Result<Option<String>> {
        command.validate()?;
        let (response, receive) = oneshot::channel();
        self.0
            .commands
            .try_send(Request { command, response })
            .context("bridge command queue unavailable")?;
        tokio::time::timeout(Duration::from_secs(11), receive)
            .await
            .context("bridge request timed out; write outcome may be unknown")?
            .context("bridge disconnected")?
    }
}
