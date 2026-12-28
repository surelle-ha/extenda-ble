use clap::Parser;
#[derive(Parser)]
struct Cli {
    #[arg(long)]
    endpoint: String,
    #[arg(long)]
    identity: std::path::PathBuf,
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    let config = extenda_client::Config {
        endpoint: args.endpoint,
        ca_pem: std::fs::read_to_string(args.identity.join("ca.pem"))?,
        certificate_pem: std::fs::read_to_string(args.identity.join("client.pem"))?,
        private_key_pem: std::fs::read_to_string(args.identity.join("client.key"))?,
    };
    let client = extenda_client::Client::new(&config)?;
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
