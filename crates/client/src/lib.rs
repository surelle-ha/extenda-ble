use anyhow::{Context, Result};
use extenda_core::{MAX_FRAME, Operation, Snapshot, VERSION};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;
pub mod bridge;
pub mod peripheral;

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    pub endpoint: String,
    pub ca_pem: String,
    pub certificate_pem: String,
    pub private_key_pem: String,
    #[serde(default)]
    pub allow_insecure: bool,
}
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    endpoint: String,
    config: Config,
}
impl Client {
    pub fn new(config: &Config) -> Result<Self> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let url = reqwest::Url::parse(&config.endpoint)?;
        anyhow::ensure!(
            (url.scheme() == "https" || (config.allow_insecure && url.scheme() == "http"))
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && url.path() == "/",
            "use an HTTPS origin; HTTP requires explicit insecure mode"
        );
        anyhow::ensure!(
            !config.allow_insecure || url.scheme() == "http",
            "insecure mode uses http:// explicitly; HTTPS always requires identity files"
        );
        let mut builder = reqwest::Client::builder()
            .https_only(!config.allow_insecure)
            .tls_built_in_root_certs(false);
        if config.allow_insecure {
            eprintln!(
                "WARNING: INSECURE MODE: no application encryption or client authentication."
            );
        } else {
            let pem = format!("{}\n{}", config.certificate_pem, config.private_key_pem);
            builder = builder
                .add_root_certificate(reqwest::Certificate::from_pem(config.ca_pem.as_bytes())?)
                .identity(reqwest::Identity::from_pem(pem.as_bytes())?);
        }
        let http = builder
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self {
            http,
            endpoint: config.endpoint.trim_end_matches('/').into(),
            config: config.clone(),
        })
    }
    pub async fn stream(&self, mut receive: impl FnMut(Snapshot)) -> Result<()> {
        let response = tokio::time::timeout(
            Duration::from_secs(15),
            self.http.get(format!("{}/v2/stream", self.endpoint)).send(),
        )
        .await
        .context("stream headers timed out")??
        .error_for_status()?;
        let mut stream = response.bytes_stream();
        let mut pending = Vec::new();
        loop {
            let chunk = tokio::time::timeout(Duration::from_secs(15), stream.next())
                .await
                .context("advertisement heartbeat timed out")?
                .context("stream closed")??;
            for byte in chunk {
                anyhow::ensure!(pending.len() < MAX_FRAME, "frame limit exceeded");
                if byte == b'\n' {
                    let snapshot: Snapshot = serde_json::from_slice(&pending)?;
                    anyhow::ensure!(snapshot.version == VERSION, "protocol version mismatch");
                    receive(snapshot);
                    pending.clear();
                } else {
                    pending.push(byte);
                }
            }
        }
    }
    /// Intentionally executes once: never replay a read or write after an ambiguous failure.
    pub async fn execute(&self, operation: Operation) -> Result<serde_json::Value> {
        operation.validate()?;
        let response = self
            .http
            .post(format!("{}/v2/execute", self.endpoint))
            .timeout(Duration::from_secs(50))
            .json(&operation)
            .send()
            .await?
            .error_for_status()?;
        anyhow::ensure!(
            response.content_length().unwrap_or(0) <= MAX_FRAME as u64,
            "response too large"
        );
        let mut data = vec![];
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            anyhow::ensure!(data.len() + chunk.len() <= MAX_FRAME, "response too large");
            data.extend_from_slice(&chunk);
        }
        let value: serde_json::Value = serde_json::from_slice(&data)?;
        if let Some(error) = value.get("error") {
            anyhow::bail!("{error}");
        }
        value
            .get("result")
            .cloned()
            .context("missing operation result")
    }
}
