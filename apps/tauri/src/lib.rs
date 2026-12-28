use extenda_core::Operation;
use tauri::{Emitter, Manager, State};
use tokio::sync::{Mutex, watch};

#[derive(Default)]
struct Runtime {
    task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    client: Mutex<Option<extenda_client::Client>>,
    stop: Mutex<Option<watch::Sender<bool>>>,
}

#[tauri::command]
fn role() -> &'static str {
    if cfg!(feature = "server") {
        "server"
    } else {
        "client"
    }
}
#[tauri::command]
fn provision(directory: String, hostname: String) -> Result<(), String> {
    if !cfg!(feature = "server") {
        return Err("Provisioning is only available in the Server build".into());
    }
    extenda_core::identity::provision(std::path::Path::new(&directory), &hostname)
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn disconnect(runtime: State<'_, Runtime>) -> Result<(), String> {
    if let Some(stop) = runtime.stop.lock().await.take() {
        let _ = stop.send(true);
    }
    if let Some(mut task) = runtime.task.lock().await.take() {
        // Server needs to release its listener and adapter before restarting.
        if cfg!(feature = "server") {
            if tokio::time::timeout(std::time::Duration::from_secs(8), &mut task)
                .await
                .is_err()
            {
                task.abort();
            }
        } else {
            task.abort();
        }
    }
    *runtime.client.lock().await = None;
    Ok(())
}
#[tauri::command]
async fn connect(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    config: extenda_client::Config,
) -> Result<(), String> {
    if cfg!(feature = "server") {
        return Err("Use the Client build to connect".into());
    }
    let client = extenda_client::Client::new(&config).map_err(|e| e.to_string())?;
    disconnect(runtime.clone()).await?;
    *runtime.client.lock().await = Some(client.clone());
    let task = tauri::async_runtime::spawn(async move {
        let mut delay = 1;
        loop {
            let _ = app.emit("connection", "connecting");
            let result = client
                .stream(|snapshot| {
                    delay = 1;
                    let _ = app.emit("snapshot", snapshot);
                })
                .await;
            let _ = app.emit(
                "connection",
                format!("Reconnecting in {delay}s: {}", result.unwrap_err()),
            );
            tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
            delay = (delay * 2).min(30);
        }
    });
    *runtime.task.lock().await = Some(task);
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
        .ok_or("Connect to a server first")?;
    client
        .execute(operation)
        .await
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn start_server(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    bind: String,
    identity: String,
    demo: bool,
) -> Result<(), String> {
    #[cfg(feature = "server")]
    {
        let config = extenda_server::Config {
            bind: bind
                .parse::<std::net::SocketAddr>()
                .map_err(|e| e.to_string())?,
            identity: identity.into(),
            adapter: 0,
            demo,
        };
        disconnect(runtime.clone()).await?;
        let (tx, rx) = watch::channel(false);
        *runtime.stop.lock().await = Some(tx);
        *runtime.task.lock().await = Some(tauri::async_runtime::spawn(async move {
            let observer = app.clone();
            if let Err(error) = extenda_server::serve_observed(config, rx, move |snapshot| {
                let _ = observer.emit("snapshot", snapshot);
            })
            .await
            {
                let _ = app.emit("connection", format!("Server stopped: {error:#}"));
            }
        }));
        Ok(())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (app, runtime, bind, identity, demo);
        Err("Install the Server build to host an adapter".into())
    }
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let window = window.clone();
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = disconnect(app.state::<Runtime>()).await;
                    let _ = window.destroy();
                });
            }
        })
        .manage(Runtime::default())
        .invoke_handler(tauri::generate_handler![
            role,
            provision,
            connect,
            disconnect,
            execute,
            start_server
        ])
        .run(tauri::generate_context!())
        .expect("Tauri failed to start");
}
