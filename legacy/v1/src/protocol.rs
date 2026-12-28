use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufRead, AsyncBufReadExt};
use uuid::Uuid;

pub const MAX_FRAME: usize = 1024 * 1024;
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Operation {
    Scan {
        seconds: u64,
    },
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
    pub fn retry_safe(&self) -> bool {
        !matches!(self, Self::Write { .. })
    }
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Scan { seconds } | Self::Observe { seconds, .. }
                if !(1..=30).contains(seconds) =>
            {
                bail!("seconds must be 1..30")
            }
            Self::Write { value, .. } if hex::decode(value)?.len() > 512 => {
                bail!("value exceeds 512 bytes");
            }
            _ => {}
        }
        Ok(())
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,
    pub operation: Operation,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub version: u32,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

// Read incrementally so an untrusted peer cannot allocate an unbounded line.
pub async fn frame<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Option<Vec<u8>>> {
    let mut out = Vec::new();
    loop {
        let buf = reader.fill_buf().await?;
        if buf.is_empty() {
            if out.is_empty() {
                return Ok(None);
            }
            bail!("truncated frame");
        }
        let end = buf.iter().position(|b| *b == b'\n');
        let n = end.map_or(buf.len(), |p| p + 1);
        if out.len() + n > MAX_FRAME {
            bail!("frame too large");
        }
        out.extend_from_slice(&buf[..n]);
        reader.consume(n);
        if end.is_some() {
            return Ok(Some(out));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn framing_limits_and_truncation() {
        assert!(frame(&mut &b"{}"[..]).await.is_err());
        assert_eq!(
            frame(&mut &b"{}\nrest"[..]).await.unwrap().unwrap(),
            b"{}\n"
        );
        assert!(
            frame(&mut vec![b'x'; MAX_FRAME + 1].as_slice())
                .await
                .is_err()
        );
    }
    #[test]
    fn reject_invalid_windows() {
        assert!(Operation::Scan { seconds: 0 }.validate().is_err());
        assert!(Operation::Scan { seconds: 31 }.validate().is_err());
    }

    #[test]
    fn write_validation_and_replay_policy() {
        let write = |value: String| Operation::Write {
            device: "test".into(),
            service: Uuid::nil(),
            characteristic: Uuid::nil(),
            value,
        };
        assert!(!write("01".into()).retry_safe());
        assert!(write("01".into()).validate().is_ok());
        assert!(write("not hex".into()).validate().is_err());
        assert!(write("00".repeat(513)).validate().is_err());
        assert!(Operation::Scan { seconds: 1 }.retry_safe());
    }

    #[tokio::test]
    async fn frames_survive_fragmentation() {
        use tokio::io::{AsyncWriteExt, BufReader};
        let (mut tx, rx) = tokio::io::duplex(8);
        let writer = tokio::spawn(async move {
            tx.write_all(b"{\"version\":").await.unwrap();
            tokio::task::yield_now().await;
            tx.write_all(b"1}\n{}\n").await.unwrap();
        });
        let mut reader = BufReader::new(rx);
        assert_eq!(
            frame(&mut reader).await.unwrap().unwrap(),
            b"{\"version\":1}\n"
        );
        assert_eq!(frame(&mut reader).await.unwrap().unwrap(), b"{}\n");
        assert!(frame(&mut reader).await.unwrap().is_none());
        writer.await.unwrap();
    }
}
