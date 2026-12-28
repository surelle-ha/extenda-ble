use bleoverip::{ble, protocol, transport};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use protocol::{Operation, Request, Response, VERSION};
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use uuid::Uuid;

#[derive(Parser)]
#[command(version, about = "Remote BLE GATT over SSH and Tailscale")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Internal stdio agent; install this binary on the Bluetooth machine.
    Agent {
        #[arg(long, default_value_t = 0)]
        adapter: usize,
    },
    /// Execute an operation on a remote Bluetooth machine.
    Remote {
        /// SSH alias or user@Tailscale-IP (configured in your SSH config).
        #[arg(long)]
        host: String,
        /// Absolute POSIX path to the remote executable.
        #[arg(long, default_value = "/usr/local/bin/bleoverip")]
        agent_path: String,
        #[arg(long, default_value_t = 0)]
        adapter: usize,
        /// Transport retries for safe operations. Writes are never retried.
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=8))]
        retries: u8,
        #[command(subcommand)]
        action: Action,
    },
}
#[derive(Subcommand)]
enum Action {
    Scan {
        #[arg(long, default_value_t = 5)]
        seconds: u64,
    },
    /// Connect, discover GATT services, then disconnect.
    Connect { device: String },
    Read {
        device: String,
        service: Uuid,
        characteristic: Uuid,
    },
    /// Write hex bytes with response. A failed transport leaves outcome unknown.
    Write {
        device: String,
        service: Uuid,
        characteristic: Uuid,
        value: String,
    },
    /// Collect notifications for a bounded observation window.
    Observe {
        device: String,
        service: Uuid,
        characteristic: Uuid,
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
}
impl From<Action> for Operation {
    fn from(a: Action) -> Self {
        match a {
            Action::Scan { seconds } => Self::Scan { seconds },
            Action::Connect { device } => Self::Connect { device },
            Action::Read {
                device,
                service,
                characteristic,
            } => Self::Read {
                device,
                service,
                characteristic,
            },
            Action::Write {
                device,
                service,
                characteristic,
                value,
            } => Self::Write {
                device,
                service,
                characteristic,
                value,
            },
            Action::Observe {
                device,
                service,
                characteristic,
                seconds,
            } => Self::Observe {
                device,
                service,
                characteristic,
                seconds,
            },
        }
    }
}

async fn agent(adapter: usize) -> Result<()> {
    let mut input = BufReader::new(tokio::io::stdin());
    let bytes = tokio::time::timeout(Duration::from_secs(20), protocol::frame(&mut input))
        .await??
        .context("no request")?;
    let request: Request = serde_json::from_slice(&bytes)?;
    if request.version != VERSION {
        bail!("unsupported protocol version");
    }
    request.operation.validate()?;
    // One process owns one operation and always releases its BLE connection.
    let mut backend = tokio::time::timeout(Duration::from_secs(10), ble::Ble::new(adapter))
        .await
        .context("adapter initialization timed out")??;
    let outcome = tokio::select! {
        r = tokio::time::timeout(Duration::from_secs(75), backend.execute(request.operation)) => match r {
            Ok(r) => r,
            Err(_) => Err(anyhow::anyhow!("BLE operation timed out")),
        },
        _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("operation interrupted")),
        // SSH closes stdin if the client vanishes. Cancel BLE work immediately.
        _ = protocol::frame(&mut input) => Err(anyhow::anyhow!("client disconnected or sent extra data")),
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), backend.cleanup()).await;
    let response = match outcome {
        Ok(value) => Response {
            version: VERSION,
            result: Some(value),
            error: None,
        },
        Err(error) => Response {
            version: VERSION,
            result: None,
            error: Some(format!("{error:#}")),
        },
    };
    let mut bytes = serde_json::to_vec(&response)?;
    if bytes.len() >= protocol::MAX_FRAME {
        bail!("response too large");
    }
    bytes.push(b'\n');
    tokio::io::stdout().write_all(&bytes).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Agent { adapter } => agent(adapter).await,
        Command::Remote {
            host,
            agent_path,
            adapter,
            retries,
            action,
        } => {
            let op = Operation::from(action);
            op.validate()?;
            let result = tokio::select! {
                result = transport::execute(&host, &agent_path, adapter, retries, op) => result?,
                _ = tokio::signal::ctrl_c() => bail!("cancelled; if writing, outcome may be unknown"),
            };
            println!("{}", serde_json::to_string_pretty(&result)?);
            Ok(())
        }
    }
}
