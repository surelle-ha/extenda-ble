use serde::Serialize;
use tauri::Manager;

#[derive(Serialize)]
pub struct UpdateEnvironment {
    version: String,
    supported: bool,
    reason: &'static str,
}

#[tauri::command]
pub fn update_environment(app: tauri::AppHandle) -> UpdateEnvironment {
    let (supported, reason) = support(&app);
    UpdateEnvironment {
        version: app.package_info().version.to_string(),
        supported,
        reason,
    }
}

fn support(_app: &tauri::AppHandle) -> (bool, &'static str) {
    if cfg!(debug_assertions) {
        return (
            false,
            "Update checks are available in installed release builds.",
        );
    }
    #[cfg(windows)]
    {
        // NSIS places its uninstaller next to the installed executable. A portable
        // ZIP must not launch an installer that leaves its original EXE outdated.
        let installed = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("uninstall.exe")))
            .is_some_and(|uninstaller| uninstaller.is_file());
        if installed {
            (true, "")
        } else {
            (
                false,
                "Install the Windows setup package to enable in-app updates.",
            )
        }
    }
    #[cfg(target_os = "linux")]
    {
        if _app.env().appimage.is_some() {
            (true, "")
        } else {
            (
                false,
                "Update this installation through your package manager, or use the AppImage for in-app updates.",
            )
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    (false, "In-app updates are not available for this platform.")
}

#[tauri::command]
pub async fn restart_after_update(app: tauri::AppHandle) -> Result<(), String> {
    super::disconnect(app.state::<super::Runtime>()).await?;
    super::stop_host(app.state::<super::Runtime>()).await?;
    app.restart();
}
