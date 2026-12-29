use clap::{Args, Parser, Subcommand};
use std::{net::SocketAddr, path::PathBuf, time::Duration};
#[derive(Parser)]
#[command(
    name = "extenda-ble-cli",
    version,
    about = "extenda-ble: share BLE devices or bridge a remote device onto your local radio"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Provision {
        #[arg(long)]
        directory: PathBuf,
        #[arg(long)]
        hostname: String,
    },
    Serve {
        #[arg(long, default_value = "127.0.0.1:7443")]
        bind: SocketAddr,
        #[arg(long)]
        identity: Option<PathBuf>,
        #[arg(long)]
        allow_insecure: bool,
        #[arg(long, default_value_t = 0)]
        adapter: usize,
        #[arg(long)]
        demo: bool,
    },
    Stream(Remote),
    Bridge {
        #[command(flatten)]
        remote: Remote,
        #[arg(long)]
        device: String,
    },
    Adapter,
    /// Verify the labelled remote diagnostic echo device without using the local radio.
    Check(Remote),
}
#[derive(Args)]
struct Remote {
    #[arg(long)]
    endpoint: String,
    #[arg(long)]
    identity: Option<PathBuf>,
    #[arg(long)]
    allow_insecure: bool,
}
impl Remote {
    fn client(self) -> anyhow::Result<extenda_client::Client> {
        let read = |name| -> anyhow::Result<String> {
            if self.allow_insecure {
                Ok(String::new())
            } else {
                Ok(std::fs::read_to_string(
                    self.identity
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("--identity required in secure mode"))?
                        .join(name),
                )?)
            }
        };
        extenda_client::Client::new(&extenda_client::Config {
            endpoint: self.endpoint.clone(),
            ca_pem: read("ca.pem")?,
            certificate_pem: read("client.pem")?,
            private_key_pem: read("client.key")?,
            allow_insecure: self.allow_insecure,
        })
    }
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Provision {
            directory,
            hostname,
        } => extenda_core::identity::provision(&directory, &hostname),
        Command::Adapter => {
            println!("{}", extenda_client::peripheral::capabilities().await?);
            Ok(())
        }
        Command::Check(remote) => {
            use extenda_core::bridge::{
                DIAGNOSTIC_CHARACTERISTIC as C, DIAGNOSTIC_SERVICE as S, Event,
            };
            let (session, profile) =
                extenda_client::bridge::Session::open(&remote.client()?, "demo-sensor".into())
                    .await?;
            anyhow::ensure!(
                profile.diagnostic,
                "refusing to write test data to a real peripheral"
            );
            let mut notifications = session.events();
            session.subscribe(S, C, true).await?;
            let expected = b"Extenda bridge test";
            session.write(S, C, expected, true).await?;
            anyhow::ensure!(
                session.read(S, C).await? == expected,
                "diagnostic read/write mismatch"
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Event::Notification {
                        service,
                        characteristic,
                        value,
                    } = notifications.recv().await?
                        && service == S
                        && characteristic == C
                        && value == "457874656e6461206272696467652074657374"
                    {
                        return Ok::<_, anyhow::Error>(());
                    }
                }
            })
            .await??;
            println!(
                "{}",
                serde_json::json!({"network_gatt_loop":"passed","read":"passed","write":"passed","notifications":"passed","local_radio":"not tested by this command","diagnostic":true})
            );
            Ok(())
        }
        Command::Serve {
            bind,
            identity,
            allow_insecure,
            adapter,
            demo,
        } => {
            let (stop, rx) = tokio::sync::watch::channel(false);
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                let _ = stop.send(true);
            });
            extenda_server::serve(
                extenda_server::Config {
                    bind,
                    identity: identity.unwrap_or_default(),
                    allow_insecure,
                    adapter,
                    demo,
                },
                rx,
            )
            .await
        }
        Command::Bridge { remote, device } => {
            let bridge =
                extenda_client::peripheral::run_recovering(remote.client()?, device, |status| {
                    eprintln!("{status}")
                });
            tokio::select! { result = bridge => result, _ = tokio::signal::ctrl_c() => Ok(()) }
        }
        Command::Stream(remote) => {
            let client = remote.client()?;
            let mut delay = 1;
            loop {
                tokio::select! {
                    result = client.stream(|s| { delay = 1; println!("{}", serde_json::to_string(&s).unwrap_or_default()); }) => eprintln!("Stream ended: {result:?}; retry in {delay}s"),
                    _ = tokio::signal::ctrl_c() => return Ok(()),
                }
                tokio::select! { _ = tokio::time::sleep(Duration::from_secs(delay)) => {}, _ = tokio::signal::ctrl_c() => return Ok(()) }
                delay = (delay * 2).min(30);
            }
        }
    }
}
