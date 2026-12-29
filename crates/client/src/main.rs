use clap::Parser;
#[derive(Parser)]
struct Cli {
    #[arg(long)]
    endpoint: String,
    #[arg(long)]
    identity: Option<std::path::PathBuf>,
    #[arg(long)]
    allow_insecure: bool,
    /// Advertise this remote peripheral through the local Windows BLE adapter.
    #[arg(long)]
    bridge_device: Option<String>,
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    let read = |name: &str| -> anyhow::Result<String> {
        if args.allow_insecure {
            Ok(String::new())
        } else {
            Ok(std::fs::read_to_string(
                args.identity
                    .as_ref()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "--identity is required unless --allow-insecure is specified"
                        )
                    })?
                    .join(name),
            )?)
        }
    };
    let config = extenda_client::Config {
        endpoint: args.endpoint,
        ca_pem: read("ca.pem")?,
        certificate_pem: read("client.pem")?,
        private_key_pem: read("client.key")?,
        allow_insecure: args.allow_insecure,
    };
    let client = extenda_client::Client::new(&config)?;
    if let Some(device) = args.bridge_device {
        extenda_client::peripheral::run_recovering(client, device, |status| eprintln!("{status}"))
            .await?;
        return Ok(());
    }
    let mut delay = 1;
    loop {
        tokio::select! {
            result = client.stream(|snapshot| { println!("{}", serde_json::to_string(&snapshot).unwrap_or_default()); delay = 1; }) => { eprintln!("stream interrupted: {result:?}; retry in {delay}s"); },
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
        tokio::select! { _ = tokio::signal::ctrl_c() => return Ok(()), _ = tokio::time::sleep(std::time::Duration::from_secs(delay)) => {} }
        delay = (delay * 2).min(30);
    }
}
