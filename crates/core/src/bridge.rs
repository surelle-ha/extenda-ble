//! A bridge connection owns one remote peripheral for its lifetime.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const DIAGNOSTIC_SERVICE: Uuid = Uuid::from_u128(0xecda0001_17fa_4653_9d45_8c176422a001);
pub const DIAGNOSTIC_CHARACTERISTIC: Uuid = Uuid::from_u128(0xecda0002_17fa_4653_9d45_8c176422a001);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Characteristic {
    pub uuid: Uuid,
    pub read: bool,
    pub write: bool,
    pub write_without_response: bool,
    pub notify: bool,
    pub indicate: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub uuid: Uuid,
    pub primary: bool,
    pub characteristics: Vec<Characteristic>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub device: String,
    pub diagnostic: bool,
    pub services: Vec<Service>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    Open {
        device: String,
    },
    Read {
        id: u64,
        service: Uuid,
        characteristic: Uuid,
    },
    Write {
        id: u64,
        service: Uuid,
        characteristic: Uuid,
        value: String,
        with_response: bool,
    },
    Subscribe {
        id: u64,
        service: Uuid,
        characteristic: Uuid,
        enabled: bool,
    },
}
impl Command {
    pub fn id(&self) -> Option<u64> {
        match self {
            Self::Open { .. } => None,
            Self::Read { id, .. } | Self::Write { id, .. } | Self::Subscribe { id, .. } => {
                Some(*id)
            }
        }
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        if let Self::Write { value, .. } = self {
            anyhow::ensure!(
                value.len() <= 1024
                    && value.len() % 2 == 0
                    && value.bytes().all(|b| b.is_ascii_hexdigit()),
                "write must contain at most 512 hex bytes"
            );
        }
        if let Self::Open { device } = self {
            anyhow::ensure!(
                !device.is_empty() && device.len() <= 256,
                "invalid device identifier"
            );
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Ready {
        profile: Profile,
    },
    Reply {
        id: u64,
        value: Option<String>,
        error: Option<String>,
    },
    Notification {
        service: Uuid,
        characteristic: Uuid,
        value: String,
    },
    Heartbeat,
    Closed {
        error: String,
    },
}
