use crate::protocol::Operation;
use anyhow::{Context, Result, anyhow};
use btleplug::{
    api::{Central, Manager as _, Peripheral as _, ScanFilter, WriteType},
    platform::{Adapter, Manager, Peripheral},
};
use futures::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

pub struct Ble {
    adapter: Adapter,
    connected: Option<Peripheral>,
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
        Ok(Self {
            adapter,
            connected: None,
        })
    }
    pub async fn cleanup(&mut self) {
        let _ = self.adapter.stop_scan().await;
        if let Some(p) = self.connected.take() {
            let _ = p.disconnect().await;
        }
    }
    async fn scan(&self, seconds: u64) -> Result<Value> {
        self.adapter.start_scan(ScanFilter::default()).await?;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        self.adapter.stop_scan().await?;
        let mut devices = Vec::new();
        for p in self.adapter.peripherals().await? {
            if let Some(props) = p.properties().await? {
                devices.push(json!({"id":p.id().to_string(),"name":props.local_name,"rssi":props.rssi,"services":props.services}));
            }
        }
        Ok(json!(devices))
    }
    async fn connect(&mut self, device: &str) -> Result<Peripheral> {
        self.scan(3).await?;
        let p = self
            .adapter
            .peripherals()
            .await?
            .into_iter()
            .find(|p| p.id().to_string() == device)
            .context("device not found; scan and use the returned id")?;
        self.connected = Some(p.clone());
        if !p.is_connected().await? {
            p.connect().await?;
        }
        p.discover_services().await?;
        Ok(p)
    }
    pub async fn execute(&mut self, op: Operation) -> Result<Value> {
        if let Operation::Scan { seconds } = op {
            return self.scan(seconds).await;
        }
        let device = match &op {
            Operation::Connect { device }
            | Operation::Read { device, .. }
            | Operation::Write { device, .. }
            | Operation::Observe { device, .. } => device,
            _ => unreachable!(),
        };
        let p = self.connect(device).await?;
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
