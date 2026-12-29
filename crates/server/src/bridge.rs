use crate::App;
use anyhow::{Context, Result, bail};
use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use btleplug::{
    api::{CharPropFlags, Peripheral as _, WriteType},
    platform::Peripheral,
};
use extenda_core::bridge::{
    Characteristic, Command, DIAGNOSTIC_CHARACTERISTIC, DIAGNOSTIC_SERVICE, Event, Profile, Service,
};
use futures::{SinkExt, StreamExt};
use std::{collections::HashMap, time::Duration};
use uuid::Uuid;

pub(crate) async fn upgrade(State(app): State<App>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(16_384).max_frame_size(16_384).on_upgrade(move |mut socket| async move {
        let mut stop = app.stop.clone();
        let result = tokio::select! { result = session(&app, &mut socket) => result, _ = stop.changed() => Err(anyhow::anyhow!("Server stopping")) };
        if let Err(error) = result {
            let _ = send(&mut socket, Event::Closed { error: format!("{error:#}") }).await;
        }
        let _ = socket.close().await;
    })
}
async fn send(socket: &mut WebSocket, event: Event) -> Result<()> {
    tokio::time::timeout(
        Duration::from_secs(3),
        socket.send(Message::Text(serde_json::to_string(&event)?.into())),
    )
    .await??;
    Ok(())
}
async fn session(app: &App, socket: &mut WebSocket) -> Result<()> {
    let first = tokio::time::timeout(Duration::from_secs(10), socket.recv())
        .await?
        .context("bridge closed")??;
    let Message::Text(text) = first else {
        bail!("first frame must open a device")
    };
    let command: Command = serde_json::from_str(&text)?;
    command.validate()?;
    let Command::Open { device } = command else {
        bail!("first frame must open a device")
    };
    let mut lease = app.sessions.claim(&device)?;
    if app.demo {
        anyhow::ensure!(
            device == "demo-sensor" || device == "demo-sensor-2",
            "diagnostic Server only provides demo-sensor and demo-sensor-2"
        );
        return diagnostic(socket, device).await;
    }
    let adapter = app
        .ble
        .lock()
        .await
        .as_ref()
        .context("scanner not ready")?
        .adapter();
    let peripheral = tokio::time::timeout(
        Duration::from_secs(3),
        crate::ble::Ble::find(&adapter, &device),
    )
    .await??;
    lease.attach(peripheral.clone());
    async {
        tokio::time::timeout(
            Duration::from_secs(12),
            crate::ble::Ble::connect(&peripheral),
        )
        .await??;
        let profile = profile(&peripheral, device)?;
        send(socket, Event::Ready { profile }).await?;
        relay(socket, peripheral).await
    }
    .await
}
fn profile(p: &Peripheral, device: String) -> Result<Profile> {
    let services: Vec<_> = p
        .services()
        .iter()
        .map(|s| Service {
            uuid: s.uuid,
            primary: s.primary,
            characteristics: s
                .characteristics
                .iter()
                .map(|c| Characteristic {
                    uuid: c.uuid,
                    read: c.properties.contains(CharPropFlags::READ),
                    write: c.properties.contains(CharPropFlags::WRITE),
                    write_without_response: c
                        .properties
                        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE),
                    notify: c.properties.contains(CharPropFlags::NOTIFY),
                    indicate: c.properties.contains(CharPropFlags::INDICATE),
                })
                .collect(),
        })
        .collect();
    anyhow::ensure!(
        services.len() <= 64
            && services
                .iter()
                .map(|s| s.characteristics.len())
                .sum::<usize>()
                <= 256,
        "GATT profile exceeds bridge limits"
    );
    Ok(Profile {
        device,
        diagnostic: false,
        services,
    })
}
async fn relay(socket: &mut WebSocket, p: Peripheral) -> Result<()> {
    let mut notifications = p.notifications().await?;
    let mut subscribed: HashMap<Uuid, Uuid> = HashMap::new();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(3));
    let mut last_peer = tokio::time::Instant::now();
    loop {
        tokio::select! {
            message = socket.recv() => {
                last_peer = tokio::time::Instant::now();
                match message.context("bridge disconnected")?? {
                    Message::Text(text) => {
                        let command: Command = serde_json::from_str(&text)?;
                        let id = command.id().context("device already open")?;
                        let result = async {
                            command.validate()?;
                            tokio::time::timeout(Duration::from_secs(8), execute(&p, command, &mut subscribed)).await.context("remote GATT timed out; write outcome may be unknown")?
                        }.await;
                        send(socket, reply(id, result)).await?;
                    }
                    Message::Close(_) => return Ok(()),
                    Message::Ping(value) => { socket.send(Message::Pong(value)).await?; }
                    Message::Pong(_) => {},
                    _ => bail!("only JSON text frames are accepted"),
                }
            }
            next = notifications.next() => {
                let n = next.context("remote notification stream ended")?;
                if let Some(service) = subscribed.get(&n.uuid) {
                    send(socket, Event::Notification { service: *service, characteristic: n.uuid, value: hex::encode(n.value) }).await?;
                }
            }
            _ = heartbeat.tick() => {
                anyhow::ensure!(last_peer.elapsed() < Duration::from_secs(20), "bridge peer heartbeat expired");
                anyhow::ensure!(tokio::time::timeout(Duration::from_secs(2), p.is_connected()).await??, "remote BLE device disconnected");
                send(socket, Event::Heartbeat).await?;
            }
        }
    }
}
fn reply(id: u64, result: Result<Option<String>>) -> Event {
    match result {
        Ok(value) => Event::Reply {
            id,
            value,
            error: None,
        },
        Err(e) => Event::Reply {
            id,
            value: None,
            error: Some(format!("{e:#}")),
        },
    }
}
async fn execute(
    p: &Peripheral,
    command: Command,
    subscribed: &mut HashMap<Uuid, Uuid>,
) -> Result<Option<String>> {
    let (service, characteristic) = match &command {
        Command::Read {
            service,
            characteristic,
            ..
        }
        | Command::Write {
            service,
            characteristic,
            ..
        }
        | Command::Subscribe {
            service,
            characteristic,
            ..
        } => (*service, *characteristic),
        Command::Open { .. } => bail!("device already open"),
    };
    let c = p
        .characteristics()
        .into_iter()
        .find(|c| c.uuid == characteristic && c.service_uuid == service)
        .context("characteristic not found")?;
    match command {
        Command::Read { .. } => Ok(Some(hex::encode(p.read(&c).await?))),
        Command::Write {
            value,
            with_response,
            ..
        } => {
            p.write(
                &c,
                &hex::decode(value)?,
                if with_response {
                    WriteType::WithResponse
                } else {
                    WriteType::WithoutResponse
                },
            )
            .await?;
            Ok(None)
        }
        Command::Subscribe { enabled, .. } => {
            if enabled {
                anyhow::ensure!(
                    !subscribed.contains_key(&characteristic)
                        || subscribed.get(&characteristic) == Some(&service),
                    "duplicate characteristic UUID cannot be routed unambiguously"
                );
                p.subscribe(&c).await?;
                subscribed.insert(characteristic, service);
            } else {
                p.unsubscribe(&c).await?;
                subscribed.remove(&characteristic);
            }
            Ok(None)
        }
        Command::Open { .. } => unreachable!(),
    }
}

/// Deterministic diagnostic only; never stands in for a real peripheral silently.
async fn diagnostic(socket: &mut WebSocket, device: String) -> Result<()> {
    let profile = Profile {
        device,
        diagnostic: true,
        services: vec![Service {
            uuid: DIAGNOSTIC_SERVICE,
            primary: true,
            characteristics: vec![Characteristic {
                uuid: DIAGNOSTIC_CHARACTERISTIC,
                read: true,
                write: true,
                write_without_response: true,
                notify: true,
                indicate: false,
            }],
        }],
    };
    send(socket, Event::Ready { profile }).await?;
    let mut value = hex::encode(b"Extenda diagnostic");
    let mut subscribed = false;
    let mut heartbeat = tokio::time::interval(Duration::from_secs(2));
    let mut last_peer = tokio::time::Instant::now();
    loop {
        tokio::select! {
            message = socket.recv() => {
                last_peer = tokio::time::Instant::now();
                match message.context("diagnostic bridge disconnected")?? {
                    Message::Text(text) => {
                        let command: Command = serde_json::from_str(&text)?;
                        command.validate()?;
                        let id = command.id().context("already open")?;
                        let result = match command {
                            Command::Read { service, characteristic, .. } if service == DIAGNOSTIC_SERVICE && characteristic == DIAGNOSTIC_CHARACTERISTIC => Ok(Some(value.clone())),
                            Command::Write { service, characteristic, value: bytes, .. } if service == DIAGNOSTIC_SERVICE && characteristic == DIAGNOSTIC_CHARACTERISTIC => { value = bytes; Ok(None) },
                            Command::Subscribe { service, characteristic, enabled, .. } if service == DIAGNOSTIC_SERVICE && characteristic == DIAGNOSTIC_CHARACTERISTIC => { subscribed = enabled; Ok(None) },
                            _ => Err(anyhow::anyhow!("unknown diagnostic characteristic")),
                        };
                        send(socket, reply(id, result)).await?;
                    }
                    Message::Close(_) => return Ok(()),
                    Message::Ping(value) => { socket.send(Message::Pong(value)).await?; }
                    Message::Pong(_) => {},
                    _ => bail!("expected text frame"),
                }
            }
            _ = heartbeat.tick() => {
                anyhow::ensure!(last_peer.elapsed() < Duration::from_secs(20), "bridge peer heartbeat expired");
                send(socket, Event::Heartbeat).await?;
                if subscribed { send(socket, Event::Notification { service: DIAGNOSTIC_SERVICE, characteristic: DIAGNOSTIC_CHARACTERISTIC, value: value.clone() }).await?; }
            }
        }
    }
}
