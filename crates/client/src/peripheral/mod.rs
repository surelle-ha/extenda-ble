//! Re-advertise a remote GATT profile through a real local BLE peripheral radio.
#[cfg(windows)]
mod windows;

use crate::{Client, bridge::Session};
use anyhow::Result;
use std::time::Duration;

pub fn supported_platform() -> bool {
    cfg!(windows)
}
pub async fn capabilities() -> Result<serde_json::Value> {
    #[cfg(windows)]
    {
        windows::capabilities().await
    }
    #[cfg(not(windows))]
    {
        Ok(
            serde_json::json!({"supported":false,"reason":"Local radio bridge is implemented for Windows only"}),
        )
    }
}
pub async fn run_recovering(
    client: Client,
    device: String,
    report: impl Fn(String) + Send + Sync + 'static,
) -> Result<()> {
    anyhow::ensure!(
        supported_platform(),
        "BLE radio bridge currently requires Windows"
    );
    let mut delay = 1;
    loop {
        report(format!("Opening remote device {device}"));
        let started = tokio::time::Instant::now();
        let result: Result<()> = async {
            let (session, profile) = Session::open(&client, device.clone()).await?;
            #[cfg(windows)]
            {
                windows::advertise(session, profile, &report).await
            }
            #[cfg(not(windows))]
            {
                let _ = (session, profile);
                anyhow::bail!("Windows required")
            }
        }
        .await;
        if started.elapsed() > Duration::from_secs(30) {
            delay = 1;
        }
        report(format!(
            "Bridge stopped; retry in {delay}s: {:#}",
            result
                .err()
                .unwrap_or_else(|| anyhow::anyhow!("connection ended"))
        ));
        // Only transport/profile setup is retried. GATT reads and writes are never replayed.
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(30);
    }
}
