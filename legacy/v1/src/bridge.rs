//! Windows USB adapter integration through VirtualHere's installed driver/client.
//! USB bytes only traverse an authenticated SSH tunnel bound to local loopback.
use crate::transport::{capture_stderr, ssh_command, validate_host};
use anyhow::{Context, Result, bail};
use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub client: PathBuf,
    pub remote_port: u16,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub address: String,
    pub in_use: bool,
}
#[derive(Debug, Clone)]
pub struct Status {
    pub devices: Vec<Device>,
    pub detail: String,
    pub attached: Option<String>,
}

#[derive(Debug)]
struct Inner {
    child: Option<Child>,
    stderr: Option<tokio::task::JoinHandle<String>>,
    desired: Option<String>,
    registered: bool,
    failures: u32,
    next_retry: tokio::time::Instant,
}
#[derive(Debug)]
pub struct Session {
    config: Config,
    port: u16,
    inner: Mutex<Inner>,
}

// Use the vendor's executable IPC mode instead of reimplementing its driver API.
pub async fn api(client: &Path, request: &str) -> Result<String> {
    if !client.is_absolute() || !client.is_file() {
        bail!("Select the installed VirtualHere client executable using its full path");
    }
    let dir = tempfile::tempdir()?;
    let result_path = dir.path().join("response.txt");
    let mut command = Command::new(client);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let status = tokio::time::timeout(
        Duration::from_secs(12),
        command
            .args(["-t", request, "-r"])
            .arg(&result_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .context("VirtualHere API timed out")??;
    if !status.success() {
        bail!("VirtualHere API process failed ({status}); start its client or service first");
    }
    if tokio::fs::metadata(&result_path)
        .await
        .context("No API response; start VirtualHere first")?
        .len()
        > 1024 * 1024
    {
        bail!("API response too large");
    }
    let response = tokio::fs::read_to_string(result_path).await?;
    let response = response
        .trim_matches(['\0', '\r', '\n', ' ', '\u{feff}'])
        .to_owned();
    if response.is_empty() || response.starts_with("FAILED") || response.starts_with("ERROR") {
        bail!("VirtualHere: {response}");
    }
    Ok(response)
}

pub fn parse_devices(list: &str, port: u16) -> Vec<Device> {
    let mut ours = false;
    let mut result = Vec::new();
    for line in list.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !line.contains("-->") {
            ours = line.ends_with(&format!("(127.0.0.1:{port})"))
                || line.ends_with(&format!("(localhost:{port})"));
            continue;
        }
        if !ours {
            continue;
        }
        // Product names can contain parentheses; status annotations follow the address.
        for (start, _) in line.match_indices('(') {
            let Some((address, _)) = line[start + 1..].split_once(')') else {
                continue;
            };
            let address = address.trim().trim_end_matches('*');
            if valid_address(address) && address.contains('.') {
                result.push(Device {
                    name: line[..start].trim_start_matches("-->").trim().to_owned(),
                    address: address.to_owned(),
                    in_use: line.contains("(In-use by you)"),
                });
                break;
            }
        }
    }
    result
}
fn valid_address(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

impl Session {
    pub fn new(config: Config) -> Result<Arc<Self>> {
        validate_host(&config.host)?;
        if !config.client.is_absolute() || !config.client.is_file() {
            bail!("Select an existing VirtualHere client executable using its full path");
        }
        if config.remote_port == 0 {
            bail!("remote port must be 1..65535");
        }
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        drop(listener); // OpenSSH must acquire the port; ExitOnForwardFailure checks it.
        Ok(Arc::new(Self {
            config,
            port,
            inner: Mutex::new(Inner {
                child: None,
                stderr: None,
                desired: None,
                registered: false,
                failures: 0,
                next_retry: tokio::time::Instant::now(),
            }),
        }))
    }
    async fn tunnel(&self, inner: &mut Inner) -> Result<()> {
        let forwarding = format!(
            "127.0.0.1:{}:127.0.0.1:{}",
            self.port, self.config.remote_port
        );
        let mut child = ssh_command()
            .args([
                "-N",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ClearAllForwardings=no",
                "-L",
                &forwarding,
                &self.config.host,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("launch SSH tunnel")?;
        let diagnostics = capture_stderr(child.stderr.take().context("missing stderr")?);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = child.try_wait()? {
                let message = diagnostics.await.unwrap_or_default();
                bail!("SSH tunnel failed ({status}): {}", message.trim());
            }
            if tokio::net::TcpStream::connect(("127.0.0.1", self.port))
                .await
                .is_ok()
            {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                bail!("SSH tunnel did not become ready");
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        inner.child = Some(child);
        inner.stderr = Some(diagnostics);
        Ok(())
    }
    pub async fn refresh(&self) -> Result<Status> {
        let mut inner = self.inner.lock().await;
        let dead = match &mut inner.child {
            Some(child) => child.try_wait()?.is_some(),
            None => true,
        };
        if dead {
            inner.child.take();
            if tokio::time::Instant::now() < inner.next_retry {
                bail!("Waiting before SSH reconnect; use Disconnect to stop recovery");
            }
            if let Err(error) = self.tunnel(&mut inner).await {
                inner.failures = inner.failures.saturating_add(1);
                let delay = (1u64 << inner.failures.min(5)).min(30);
                inner.next_retry = tokio::time::Instant::now() + Duration::from_secs(delay);
                return Err(error.context(format!("Retry in {delay}s")));
            }
            inner.failures = 0;
            // The previous attachment may no longer exist after a tunnel restart.
            // Only the explicitly selected device is eligible for reattachment.
            if let Some(address) = &inner.desired {
                let _ = api(&self.config.client, &format!("STOP USING,{address}")).await;
            }
        }
        let hub = format!("127.0.0.1:{}", self.port);
        // A restarted vendor client can forget the hub while SSH remains healthy.
        if inner.registered {
            let hubs = api(&self.config.client, "MANUAL HUB LIST").await?;
            inner.registered = hub_registered(&hubs, &hub);
        }
        if !inner.registered {
            api(&self.config.client, &format!("MANUAL HUB ADD,{hub}")).await?;
            inner.registered = true;
        }
        let list = api(&self.config.client, "LIST").await?;
        let devices = parse_devices(&list, self.port);
        if let Some(address) = &inner.desired
            && let Some(device) = devices.iter().find(|d| &d.address == address)
            && !device.in_use
        {
            api(&self.config.client, &format!("USE,{address}")).await?;
        }
        let attached = devices
            .iter()
            .find(|d| d.in_use && inner.desired.as_ref() == Some(&d.address))
            .map(|d| d.address.clone());
        Ok(Status {
            devices,
            attached,
            detail: format!(
                "SSH tunnel active · localhost:{} → remote localhost:{}",
                self.port, self.config.remote_port
            ),
        })
    }
    pub async fn attach(&self, device: Device) -> Result<String> {
        let mut inner = self.inner.lock().await;
        if inner.desired.is_some() {
            bail!("Detach the current adapter before selecting another");
        }
        // Confirm that the address belongs to our tunnel, never another configured hub.
        let list = api(&self.config.client, "LIST").await?;
        if !parse_devices(&list, self.port)
            .iter()
            .any(|d| d.address == device.address)
        {
            bail!("Device no longer belongs to this tunnel; refresh the list");
        }
        // Track intent before IPC: a timed-out call may still have imported the device.
        inner.desired = Some(device.address.clone());
        api(&self.config.client, &format!("USE,{}", device.address)).await?;
        Ok(format!(
            "Attachment acknowledged for {}. Check Windows Bluetooth settings for driver readiness.",
            device.name
        ))
    }
    pub async fn detach(&self) -> Result<()> {
        let mut inner = self.inner.lock().await;
        if let Some(address) = &inner.desired {
            api(&self.config.client, &format!("STOP USING,{address}")).await?;
            inner.desired = None;
        }
        Ok(())
    }
    pub async fn stop(&self) -> Result<()> {
        let detached = self.detach().await;
        let mut inner = self.inner.lock().await;
        if let Some(mut child) = inner.child.take() {
            let _ = child.kill().await;
        }
        if inner.registered {
            let _ = api(
                &self.config.client,
                &format!("MANUAL HUB REMOVE,127.0.0.1:{}", self.port),
            )
            .await;
            inner.registered = false;
        }
        detached
    }
}

fn hub_registered(list: &str, hub: &str) -> bool {
    list.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ':'))
        .any(|entry| entry == hub)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_devices_from_our_loopback_hub_can_be_attached() {
        let list = "Other (remote:7575)\n --> Disk (remote.1)\nCanada (127.0.0.1:40000)\n --> Bluetooth Radio (localhost.22) (In-use by you)\n --> Bad (a,b)\nOther (127.0.0.1:40001)\n --> Keyboard (localhost.33)";
        assert_eq!(
            parse_devices(list, 40000),
            vec![Device {
                name: "Bluetooth Radio".into(),
                address: "localhost.22".into(),
                in_use: true
            }]
        );
    }

    #[test]
    fn preserves_product_parentheses_and_ignores_other_users() {
        let list = "Canada (localhost:40000)\n --> Bluetooth (HCI) Radio (canada.22*) (In-use by you)\n --> Other radio (canada.23) (In-use by:someone else)";
        let devices = parse_devices(list, 40000);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "Bluetooth (HCI) Radio");
        assert_eq!(devices[0].address, "canada.22");
        assert!(devices[0].in_use);
        assert!(!devices[1].in_use);
        assert!(parse_devices(list, 40001).is_empty());
    }

    #[test]
    fn detects_lost_hub_after_vendor_client_restart() {
        assert!(hub_registered(
            "Hubs:\n127.0.0.1:40000\n",
            "127.0.0.1:40000"
        ));
        assert!(!hub_registered("127.0.0.1:400001", "127.0.0.1:40000"));
        assert!(!hub_registered("No hubs", "127.0.0.1:40000"));
    }
}
