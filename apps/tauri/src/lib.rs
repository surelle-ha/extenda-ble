use extenda_core::Operation;
mod preferences;
mod updates;
use tauri::{Emitter, Manager, State};
use tokio::sync::{Mutex, watch};

#[derive(Default)]
struct Runtime {
    host: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    host_stop: Mutex<Option<watch::Sender<bool>>>,
    stream: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    bridge: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    client: Mutex<Option<extenda_client::Client>>,
}
#[tauri::command]
async fn capabilities() -> Result<serde_json::Value, String> {
    extenda_client::peripheral::capabilities()
        .await
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn provision(directory: String, hostname: String) -> Result<(), String> {
    extenda_core::identity::provision(std::path::Path::new(&directory), &hostname)
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn stop_bridge(runtime: State<'_, Runtime>) -> Result<(), String> {
    if let Some(task) = runtime.bridge.lock().await.take() {
        task.abort();
        let _ = task.await;
    }
    Ok(())
}
#[tauri::command]
async fn disconnect(runtime: State<'_, Runtime>) -> Result<(), String> {
    stop_bridge(runtime.clone()).await?;
    if let Some(task) = runtime.stream.lock().await.take() {
        task.abort();
        let _ = task.await;
    }
    *runtime.client.lock().await = None;
    Ok(())
}
#[tauri::command]
async fn stop_host(runtime: State<'_, Runtime>) -> Result<(), String> {
    if let Some(stop) = runtime.host_stop.lock().await.take() {
        let _ = stop.send(true);
    }
    if let Some(mut task) = runtime.host.lock().await.take()
        && tokio::time::timeout(std::time::Duration::from_secs(8), &mut task)
            .await
            .is_err()
    {
        task.abort();
        let _ = task.await;
    }
    Ok(())
}
#[tauri::command]
async fn connect(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    config: extenda_client::Config,
) -> Result<(), String> {
    let client = extenda_client::Client::new(&config).map_err(|e| format!("{e:#}"))?;
    disconnect(runtime.clone()).await?;
    *runtime.client.lock().await = Some(client.clone());
    *runtime.stream.lock().await = Some(tauri::async_runtime::spawn(async move {
        let mut delay = 1;
        loop {
            let _ = app.emit("connection", "Connecting");
            let result = client
                .stream(|snapshot| {
                    delay = 1;
                    let _ = app.emit("snapshot", snapshot);
                })
                .await;
            let _ = app.emit(
                "connection",
                format!(
                    "Retrying in {delay}s: {}",
                    result.err().map(|e| format!("{e:#}")).unwrap_or_default()
                ),
            );
            tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
            delay = (delay * 2).min(30);
        }
    }));
    Ok(())
}
#[tauri::command]
async fn start_bridge(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    device: String,
) -> Result<(), String> {
    let client = runtime
        .client
        .lock()
        .await
        .clone()
        .ok_or("Connect to a remote PC first")?;
    stop_bridge(runtime.clone()).await?;
    *runtime.bridge.lock().await = Some(tauri::async_runtime::spawn(async move {
        let output = app.clone();
        if let Err(error) =
            extenda_client::peripheral::run_recovering(client, device, move |status| {
                let _ = output.emit("bridge", status);
            })
            .await
        {
            let _ = app.emit("bridge", format!("Bridge unavailable: {error:#}"));
        }
    }));
    Ok(())
}
#[tauri::command]
async fn execute(
    runtime: State<'_, Runtime>,
    operation: Operation,
) -> Result<serde_json::Value, String> {
    let client = runtime
        .client
        .lock()
        .await
        .clone()
        .ok_or("Connect to a remote PC first")?;
    client
        .execute(operation)
        .await
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn start_host(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    bind: String,
    identity: String,
    allow_insecure: bool,
    demo: bool,
) -> Result<(), String> {
    let config = extenda_server::Config {
        bind: bind
            .parse()
            .map_err(|e: std::net::AddrParseError| e.to_string())?,
        identity: identity.into(),
        adapter: 0,
        demo,
        allow_insecure,
    };
    stop_host(runtime.clone()).await?;
    let (tx, mut rx) = watch::channel(false);
    *runtime.host_stop.lock().await = Some(tx);
    *runtime.host.lock().await = Some(tauri::async_runtime::spawn(async move {
        let mut delay = 1;
        loop {
            let observer = app.clone();
            let result =
                extenda_server::serve_observed(config.clone(), rx.clone(), move |snapshot| {
                    let _ = observer.emit("local_snapshot", snapshot);
                })
                .await;
            if *rx.borrow() {
                break;
            }
            let _ = app.emit(
                "host_recovery",
                format!(
                    "Sharing retries in {delay}s: {}",
                    result
                        .err()
                        .map(|e| format!("{e:#}"))
                        .unwrap_or_else(|| "host stopped".into())
                ),
            );
            tokio::select! { _ = rx.changed() => break, _ = tokio::time::sleep(std::time::Duration::from_secs(delay)) => {} }
            delay = (delay * 2).min(30);
        }
    }));
    Ok(())
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let window = window.clone();
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = disconnect(app.state::<Runtime>()).await;
                    let _ = stop_host(app.state::<Runtime>()).await;
                    let _ = window.destroy();
                });
            }
        })
        .manage(Runtime::default())
        .invoke_handler(tauri::generate_handler![
            capabilities,
            provision,
            connect,
            disconnect,
            execute,
            start_host,
            stop_host,
            start_bridge,
            stop_bridge,
            updates::update_environment,
            updates::restart_after_update,
            preferences::load_preferences,
            preferences::save_preferences,
            preferences::import_identity
        ])
        .run(tauri::generate_context!())
        .expect("Tauri failed to start");
}
