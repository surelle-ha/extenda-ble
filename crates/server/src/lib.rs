mod ble;
mod bridge;
mod sessions;
use anyhow::{Context, Result};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    http::header,
    response::IntoResponse,
    routing::{get, post},
};
use btleplug::api::{Central, CentralEvent, Peripheral as _, ScanFilter};
use extenda_core::{Advertisement, Operation, Snapshot, VERSION};
use futures::StreamExt;
use std::{
    collections::{BTreeMap, HashMap},
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, watch};

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub identity: PathBuf,
    pub adapter: usize,
    pub demo: bool,
    pub allow_insecure: bool,
}
#[derive(Clone)]
struct App {
    snapshot: watch::Receiver<Snapshot>,
    ble: Arc<Mutex<Option<ble::Ble>>>,
    demo: bool,
    stop: watch::Receiver<bool>,
    sessions: sessions::Sessions,
}

pub async fn serve(config: Config, stop: watch::Receiver<bool>) -> Result<()> {
    serve_observed(config, stop.clone(), |_| {}).await
}
pub async fn serve_observed(
    config: Config,
    mut stop: watch::Receiver<bool>,
    observer: impl Fn(Snapshot) + Send + 'static,
) -> Result<()> {
    anyhow::ensure!(
        config.allow_insecure || !config.identity.as_os_str().is_empty(),
        "identity directory required in secure mode; use --allow-insecure explicitly for HTTP"
    );
    if config.allow_insecure {
        eprintln!(
            "WARNING: INSECURE MODE: HTTP has no application encryption or client authentication. Anyone with network access can control BLE devices."
        );
    }
    let tls = if config.allow_insecure {
        None
    } else {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let ca = std::fs::read(config.identity.join("ca.pem"))?;
        let mut roots = rustls::RootCertStore::empty();
        for cert in rustls_pemfile::certs(&mut ca.as_slice()) {
            roots.add(cert?)?;
        }
        let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
            Arc::new(roots),
            provider.clone(),
        )
        .build()?;
        let cert = std::fs::read(config.identity.join("server.pem"))?;
        let key = std::fs::read(config.identity.join("server.key"))?;
        let certs =
            rustls_pemfile::certs(&mut cert.as_slice()).collect::<std::io::Result<Vec<_>>>()?;
        let key =
            rustls_pemfile::private_key(&mut key.as_slice())?.context("private key missing")?;
        let tls = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_client_cert_verifier(verifier)
            .with_single_cert(certs, key)?;
        Some(tls)
    };
    let (tx, rx) = watch::channel(Snapshot {
        version: VERSION,
        sequence: 0,
        devices: vec![],
        status: "starting".into(),
        error: None,
    });
    let ble = Arc::new(Mutex::new(None));
    let scanner = tokio::spawn(scan_loop(config.clone(), ble.clone(), tx, stop.clone()));
    let mut local_rx = rx.clone();
    let observed = tokio::spawn(async move {
        while local_rx.changed().await.is_ok() {
            observer(local_rx.borrow_and_update().clone());
        }
    });
    let sessions = sessions::Sessions::default();
    let app = Router::new()
        .route("/v2/stream", get(stream))
        .route("/v2/execute", post(execute))
        .route("/v3/bridge", get(bridge::upgrade))
        .layer(DefaultBodyLimit::max(16_384))
        .with_state(App {
            snapshot: rx,
            ble: ble.clone(),
            demo: config.demo,
            stop: stop.clone(),
            sessions: sessions.clone(),
        });
    let handle = axum_server::Handle::new();
    let server_handle = handle.clone();
    let server = async move {
        if let Some(tls) = tls {
            axum_server::bind_rustls(
                config.bind,
                axum_server::tls_rustls::RustlsConfig::from_config(Arc::new(tls)),
            )
            .handle(server_handle)
            .serve(app.into_make_service())
            .await
        } else {
            axum_server::bind(config.bind)
                .handle(server_handle)
                .serve(app.into_make_service())
                .await
        }
    };
    tokio::pin!(server);
    let result = tokio::select! { result = &mut server => result.map_err(anyhow::Error::from), _ = stop.changed() => Ok(()) };
    handle.graceful_shutdown(Some(Duration::from_secs(3)));
    scanner.abort();
    observed.abort();
    if let Some(backend) = ble.lock().await.take() {
        let _ = backend.adapter().stop_scan().await;
    }
    sessions
        .shutdown()
        .await
        .context("BLE session cleanup did not complete")?;
    result
}
async fn stream(State(app): State<App>) -> impl IntoResponse {
    let mut rx = app.snapshot;
    let body = async_stream::stream! {
        loop {
            let snapshot = rx.borrow_and_update().clone();
            let mut bytes = serde_json::to_vec(&snapshot).unwrap_or_default(); bytes.push(b'\n');
            yield Ok::<Bytes, std::convert::Infallible>(Bytes::from(bytes));
            if rx.changed().await.is_err() { break; }
        }
    };
    (
        [
            (header::CONTENT_TYPE, "application/x-ndjson"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(body),
    )
}
async fn execute(State(app): State<App>, Json(op): Json<Operation>) -> Json<serde_json::Value> {
    let result = async {
        op.validate()?;
        let device = match &op {
            Operation::Connect { device }
            | Operation::Read { device, .. }
            | Operation::Write { device, .. }
            | Operation::Observe { device, .. } => device,
        };
        let mut lease = app.sessions.claim(device)?;
        let adapter = app
            .ble
            .lock()
            .await
            .as_ref()
            .context("scanner not ready")?
            .adapter();
        let peripheral =
            tokio::time::timeout(Duration::from_secs(3), ble::Ble::find(&adapter, device))
                .await??;
        lease.attach(peripheral.clone());
        match tokio::time::timeout(Duration::from_secs(40), ble::Ble::execute(&peripheral, op))
            .await
        {
            Ok(result) => result,
            Err(_) => Err(anyhow::anyhow!(
                "GATT timed out; write outcome may be unknown"
            )),
        }
    }
    .await;
    Json(match result {
        Ok(value) => serde_json::json!({"result":value}),
        Err(e) => serde_json::json!({"error":format!("{e:#}")}),
    })
}
async fn scan_loop(
    config: Config,
    backend: Arc<Mutex<Option<ble::Ble>>>,
    tx: watch::Sender<Snapshot>,
    mut stop: watch::Receiver<bool>,
) {
    let mut sequence = 0;
    loop {
        if *stop.borrow() {
            break;
        }
        let result = scan(&config, &backend, &tx, &mut sequence, &mut stop).await;
        if let Err(error) = result {
            sequence += 1;
            tx.send_replace(Snapshot {
                version: VERSION,
                sequence,
                devices: vec![],
                status: "recovering".into(),
                error: Some(format!("{error:#}")),
            });
        }
        if let Some(old) = backend.lock().await.take() {
            let _ = old.adapter().stop_scan().await;
        }
        tokio::select! { _ = stop.changed() => break, _ = tokio::time::sleep(Duration::from_secs(3)) => {} }
    }
}
async fn scan(
    config: &Config,
    backend: &Arc<Mutex<Option<ble::Ble>>>,
    tx: &watch::Sender<Snapshot>,
    sequence: &mut u64,
    stop: &mut watch::Receiver<bool>,
) -> Result<()> {
    if config.demo {
        loop {
            *sequence += 1;
            tx.send_replace(Snapshot {
                version: VERSION,
                sequence: *sequence,
                devices: ["demo-sensor", "demo-sensor-2"]
                    .into_iter()
                    .map(|id| Advertisement {
                        id: id.into(),
                        name: Some(format!("{id} (simulated)")),
                        rssi: Some(-55),
                        services: vec![],
                        manufacturer_data: BTreeMap::new(),
                        service_data: BTreeMap::new(),
                        last_seen_ms: now(),
                    })
                    .collect(),
                status: "demo".into(),
                error: None,
            });
            tokio::select! { _ = stop.changed() => return Ok(()), _ = tokio::time::sleep(Duration::from_secs(2)) => {} }
        }
    }
    let ble =
        tokio::time::timeout(Duration::from_secs(15), ble::Ble::new(config.adapter)).await??;
    let adapter = ble.adapter();
    let mut events = tokio::time::timeout(Duration::from_secs(10), adapter.events()).await??;
    tokio::time::timeout(
        Duration::from_secs(10),
        adapter.start_scan(ScanFilter::default()),
    )
    .await??;
    *backend.lock().await = Some(ble);
    let mut seen = HashMap::new();
    let mut interval = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = stop.changed() => return Ok(()),
            event = events.next() => {
                match event.context("adapter event stream ended")? {
                    CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) | CentralEvent::ManufacturerDataAdvertisement { id, .. } | CentralEvent::ServiceDataAdvertisement { id, .. } | CentralEvent::ServicesAdvertisement { id, .. } => { seen.insert(id.to_string(), now()); },
                    _ => {},
                }
            }
            _ = interval.tick() => {
                let time = now(); seen.retain(|_, last| time.saturating_sub(*last) < 30_000);
                let mut devices = vec![];
                for p in tokio::time::timeout(Duration::from_secs(5), adapter.peripherals()).await?? {
                    let id = p.id().to_string();
                    let Some(last_seen_ms) = seen.get(&id).copied() else { continue; };
                    if let Some(props) = tokio::time::timeout(Duration::from_secs(2), p.properties()).await?? {
                        devices.push(Advertisement { id, name: props.local_name, rssi: props.rssi, services: props.services,
                            manufacturer_data: props.manufacturer_data.into_iter().map(|(k,v)| (k,hex::encode(v))).collect(),
                            service_data: props.service_data.into_iter().map(|(k,v)| (k,hex::encode(v))).collect(), last_seen_ms });
                    }
                }
                devices.sort_by(|a,b| a.id.cmp(&b.id)); devices.truncate(256);
                *sequence += 1;
                tx.send_replace(Snapshot { version: VERSION, sequence: *sequence, devices, status: "scanning".into(), error: None });
            }
        }
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
