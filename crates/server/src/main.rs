use clap::{Parser, Subcommand};
use std::{net::SocketAddr, path::PathBuf};
#[derive(Parser)]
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
    Run {
        #[arg(long, default_value = "127.0.0.1:7443")]
        bind: SocketAddr,
        #[arg(long)]
        identity: PathBuf,
        #[arg(long, default_value_t = 0)]
        adapter: usize,
        #[arg(long)]
        demo: bool,
    },
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Provision {
            directory,
            hostname,
        } => extenda_core::identity::provision(&directory, &hostname),
        Command::Run {
            bind,
            identity,
            adapter,
            demo,
        } => {
            let (tx, rx) = tokio::sync::watch::channel(false);
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                let _ = tx.send(true);
            });
            extenda_server::serve(
                extenda_server::Config {
                    bind,
                    identity,
                    adapter,
                    demo,
                },
                rx,
            )
            .await
        }
    }
}
