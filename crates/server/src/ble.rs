use anyhow::{Context, Result, anyhow};
use btleplug::{
    api::{Central, Manager as _, Peripheral as _, WriteType},
    platform::{Adapter, Manager, Peripheral},
};
use extenda_core::Operation;
use futures::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

pub struct Ble {
    adapter: Adapter,
}
impl Ble {
    pub async fn new(index: usize) -> Result<Self> {
        let adapter = Manager::new()
            .await?
            .adapters()
            .await?
            .into_iter()
            .nth(index)
            .context("Bluetooth adapter not found")?;
        Ok(Self { adapter })
    }
    pub fn adapter(&self) -> Adapter {
        self.adapter.clone()
    }
    pub(crate) async fn find(adapter: &Adapter, device: &str) -> Result<Peripheral> {
        adapter
            .peripherals()
            .await?
            .into_iter()
            .find(|p| p.id().to_string() == device)
            .context("device not found; scan and use the returned id")
    }
    pub(crate) async fn connect(p: &Peripheral) -> Result<()> {
        if !p.is_connected().await? {
            p.connect().await?;
        }
        p.discover_services().await?;
        Ok(())
    }
    pub async fn execute(p: &Peripheral, op: Operation) -> Result<Value> {
        let device = match &op {
            Operation::Connect { device }
            | Operation::Read { device, .. }
            | Operation::Write { device, .. }
            | Operation::Observe { device, .. } => device,
        };
        Self::connect(p).await?;
        if matches!(op, Operation::Connect { .. }) {
            return Ok(
                json!({"device":device,"connected":true,"services":p.services().iter().map(|s| json!({"uuid":s.uuid,"primary":s.primary,"characteristics":s.characteristics.iter().map(|c| json!({"uuid":c.uuid,"properties":format!("{:?}", c.properties)})).collect::<Vec<_>>()})).collect::<Vec<_>>()}),
            );
        }
        let (service, characteristic): (Uuid, Uuid) = match &op {
            Operation::Read {
                service,
                characteristic,
                ..
            }
            | Operation::Write {
                service,
                characteristic,
                ..
            }
            | Operation::Observe {
                service,
                characteristic,
                ..
            } => (*service, *characteristic),
            _ => unreachable!(),
        };
        let c = p
            .characteristics()
            .into_iter()
            .find(|c| c.uuid == characteristic && c.service_uuid == service)
            .ok_or_else(|| anyhow!("characteristic not found in service"))?;
        match op {
            Operation::Read { .. } => Ok(json!({"value":hex::encode(p.read(&c).await?)})),
            Operation::Write { value, .. } => {
                p.write(&c, &hex::decode(value)?, WriteType::WithResponse)
                    .await?;
                Ok(json!({"written":true}))
            }
            Operation::Observe { seconds, .. } => {
                let mut stream = p.notifications().await?;
                p.subscribe(&c).await?;
                let deadline = tokio::time::sleep(Duration::from_secs(seconds));
                tokio::pin!(deadline);
                let mut values = Vec::new();
                loop {
                    tokio::select! {
                        _ = &mut deadline => break,
                        next = stream.next() => match next {
                            Some(n) if n.uuid == characteristic => {
                                values.push(hex::encode(n.value));
                                if values.len() >= 256 { break; }
                            }
                            Some(_) => {},
                            None => return Err(anyhow!("notification stream ended")),
                        }
                    }
                }
                p.unsubscribe(&c).await?;
                Ok(json!({"values":values}))
            }
            _ => unreachable!(),
        }
    }
}
