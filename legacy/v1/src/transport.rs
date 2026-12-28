use crate::protocol::{self, Operation, Request, Response, VERSION};
use anyhow::{Context, Result, bail};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncWriteExt, BufReader},
    process::Command,
};

pub(crate) fn validate_host(host: &str) -> Result<()> {
    if host.is_empty()
        || host.starts_with('-')
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"@._:-".contains(&b))
    {
        bail!("invalid SSH destination");
    }
    Ok(())
}

fn validate_target(host: &str, path: &str) -> Result<()> {
    validate_host(host)?;
    // SSH sends remote commands through a shell. Restrict paths to literal tokens.
    if !path.starts_with('/')
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
    {
        bail!("agent path must be an absolute POSIX path without shell metacharacters");
    }
    Ok(())
}

pub(crate) fn ssh_command() -> Command {
    let mut command = Command::new("ssh");
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command.args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=3",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ForwardX11=no",
        "-o",
        "ControlMaster=no",
        "-o",
        "ControlPath=none",
        "-o",
        "RemoteCommand=none",
        "-o",
        "RequestTTY=no",
    ]);
    command.kill_on_drop(true);
    command
}

async fn once(host: &str, path: &str, adapter: usize, op: Operation) -> Result<Response> {
    let mut child = ssh_command()
        .args(["-o", "ClearAllForwardings=yes", host])
        .arg(format!("{path} agent --adapter {adapter}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("launch OpenSSH client")?;
    let diagnostics = capture_stderr(child.stderr.take().context("SSH stderr unavailable")?);
    let mut stdin = child.stdin.take().context("SSH stdin unavailable")?;
    let mut bytes = serde_json::to_vec(&Request {
        version: VERSION,
        operation: op,
    })?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await?;
    stdin.flush().await?;
    // Keep stdin open: EOF tells the agent that the client has disconnected.
    let mut stdout = BufReader::new(child.stdout.take().context("SSH stdout unavailable")?);
    let bytes = match protocol::frame(&mut stdout).await? {
        Some(bytes) => bytes,
        None => {
            let _ = child.wait().await;
            let diagnostic = diagnostics.await.unwrap_or_default();
            bail!("SSH closed before response: {}", diagnostic.trim());
        }
    };
    let response = serde_json::from_slice(&bytes).context("invalid agent response")?;
    drop(stdin);
    if !child.wait().await?.success() {
        bail!("SSH or remote agent exited unsuccessfully");
    }
    Ok(response)
}

pub(crate) fn capture_stderr(
    mut reader: tokio::process::ChildStderr,
) -> tokio::task::JoinHandle<String> {
    use tokio::io::AsyncReadExt;
    tokio::spawn(async move {
        let mut saved = Vec::new();
        let mut buffer = [0; 1024];
        while let Ok(n) = reader.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let keep = n.min(16_384usize.saturating_sub(saved.len()));
            saved.extend_from_slice(&buffer[..keep]);
        }
        String::from_utf8_lossy(&saved).into_owned()
    })
}

pub async fn execute(
    host: &str,
    path: &str,
    adapter: usize,
    retries: u8,
    op: Operation,
) -> Result<serde_json::Value> {
    validate_target(host, path)?;
    if retries > 8 {
        bail!("retries must be 0..8");
    }
    let attempts = if op.retry_safe() { retries + 1 } else { 1 };
    for attempt in 0..attempts {
        let result = tokio::time::timeout(
            Duration::from_secs(110),
            once(host, path, adapter, op.clone()),
        )
        .await;
        let error = match result {
            Ok(Ok(response)) => {
                if response.version != VERSION {
                    bail!("protocol version mismatch");
                }
                if let Some(error) = response.error {
                    anyhow::anyhow!("remote BLE error: {error}")
                } else {
                    return response.result.context("agent returned no result");
                }
            }
            Ok(Err(error)) => error,
            Err(_) => anyhow::anyhow!("transport timed out"),
        };
        if attempt + 1 == attempts {
            return Err(error).context(if op.retry_safe() {
                "transport retries exhausted"
            } else {
                "write outcome unknown; inspect device before retrying"
            });
        }
        let delay = 1u64 << attempt;
        eprintln!("Operation interrupted: {error:#}; reconnecting in {delay}s");
        tokio::time::sleep(Duration::from_secs(delay)).await;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_shell_and_option_injection() {
        for host in ["-oProxyCommand=evil", "user@host;id", "host\ncmd", ""] {
            assert!(validate_target(host, "/bin/bleoverip").is_err());
        }
        for path in ["relative", "/bin/a;id", "/bin/$(id)", "/path with spaces"] {
            assert!(validate_target("user@host", path).is_err());
        }
        assert!(validate_target("user@100.64.0.2", "/usr/local/bin/bleoverip").is_ok());
    }
}
