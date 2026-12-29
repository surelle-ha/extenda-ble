pub mod bridge;
pub mod identity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const VERSION: u32 = 2;
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Advertisement {
    pub id: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
    pub services: Vec<Uuid>,
    pub manufacturer_data: BTreeMap<u16, String>,
    pub service_data: BTreeMap<Uuid, String>,
    pub last_seen_ms: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub sequence: u64,
    pub devices: Vec<Advertisement>,
    pub status: String,
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Operation {
    Connect {
        device: String,
    },
    Read {
        device: String,
        service: Uuid,
        characteristic: Uuid,
    },
    Write {
        device: String,
        service: Uuid,
        characteristic: Uuid,
        value: String,
    },
    Observe {
        device: String,
        service: Uuid,
        characteristic: Uuid,
        seconds: u64,
    },
}
impl Operation {
    pub fn validate(&self) -> anyhow::Result<()> {
        if let Self::Write { value, .. } = self {
            anyhow::ensure!(
                value.len() <= 1024
                    && value.len() % 2 == 0
                    && value.bytes().all(|c| c.is_ascii_hexdigit()),
                "write must be at most 512 hex bytes"
            );
        }
        if let Self::Observe { seconds, .. } = self {
            anyhow::ensure!(
                (1..=30).contains(seconds),
                "observation must last 1..30 seconds"
            );
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writes_are_bounded() {
        let op = Operation::Write {
            device: "a".into(),
            service: Uuid::nil(),
            characteristic: Uuid::nil(),
            value: "00".repeat(513),
        };
        assert!(op.validate().is_err());
    }
}
