#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod history;
use ntk_core::{cancellable, Report, Window};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::Manager;
use tokio::sync::watch;

struct Session {
    generation: watch::Sender<u32>,
}
impl Session {
    fn advance(&self) -> u32 {
        self.generation.send_modify(|n| *n = n.wrapping_add(1));
        *self.generation.borrow()
    }
    async fn run<T>(
        &self,
        id: u32,
        job: impl Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        let mut stop = self.generation.subscribe();
        cancellable(stop.wait_for(|n| *n != id), job)
            .await
            .map_err(|code| format!("[{code:?}] {}", code.message()))?
    }
}
#[tauri::command]
fn begin(state: tauri::State<'_, Session>) -> u32 {
    state.advance()
}
#[tauri::command]
fn cancel(state: tauri::State<'_, Session>) {
    state.advance();
}
#[tauri::command]
async fn diagnose(
    state: tauri::State<'_, Session>,
    id: u32,
    target: String,
    port: Option<u16>,
    plan: Option<ntk_core::Plan>,
    seconds: u64,
) -> Result<Report, String> {
    state
        .run(
            id,
            plan.unwrap_or_default()
                .run(&target, port, Duration::from_secs(seconds.clamp(1, 60))),
        )
        .await
}
#[tauri::command]
async fn monitor(
    state: tauri::State<'_, Session>,
    id: u32,
    target: String,
    seconds: u64,
    updates: tauri::ipc::Channel<Window>,
) -> Result<(), String> {
    state
        .run(
            id,
            ntk_core::monitor(
                &target,
                Duration::from_secs(seconds.clamp(1, 60)),
                |window| {
                    updates
                        .send(window.clone())
                        .map_err(|_| "監測通道已關閉".into())
                },
            ),
        )
        .await
}
#[tauri::command]
fn cidr(input: String) -> Result<String, String> {
    ntk_core::cidr(&input)
}
#[tauri::command]
async fn local(
    state: tauri::State<'_, Session>,
    id: u32,
    port: Option<u16>,
    connections: Option<bool>,
) -> Result<String, String> {
    if connections.unwrap_or(false) {
        state.run(id, ntk_core::connections(port, false)).await
    } else {
        state.run(id, ntk_core::local(port)).await
    }
}
#[tauri::command]
async fn path_check(
    state: tauri::State<'_, Session>,
    id: u32,
    target: String,
    kind: String,
    servers: String,
    seconds: u64,
    redact: bool,
) -> Result<String, String> {
    let limit = Duration::from_secs(seconds.clamp(1, 60));
    state
        .run(id, async {
            if kind == "trace" {
                ntk_core::paths::trace(&target, limit, redact).await
            } else {
                ntk_core::paths::dns(&target, &kind, &servers, limit, redact).await
            }
        })
        .await
}
#[tauri::command]
async fn developer(
    state: tauri::State<'_, Session>,
    id: u32,
    kind: String,
    input: ntk_core::developer::Input,
    seconds: u64,
) -> Result<String, String> {
    state
        .run(
            id,
            ntk_core::developer::run(&kind, input, Duration::from_secs(seconds.clamp(1, 60))),
        )
        .await
}
static ENGLISH: AtomicBool = AtomicBool::new(false);
static HIDE_NOTICE_SENT: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn tray_language(app: tauri::AppHandle, english: bool) -> Result<(), String> {
    ENGLISH.store(english, Ordering::Relaxed);
    let Some(menu) = app.try_state::<tauri::menu::Menu<tauri::Wry>>() else {
        return Ok(());
    };
    for (id, zh, en) in [
        ("show", "開啟 Network Toolkit", "Open Network Toolkit"),
        ("hide", "隱藏視窗", "Hide window"),
        ("quit", "結束", "Quit"),
    ] {
        if let Some(item) = menu.get(id) {
            if let Some(text) = item.as_menuitem() {
                text.set_text(if english { en } else { zh })
                    .map_err(|_| "Tray menu unavailable")?
            }
        }
    }
    Ok(())
}
fn smoke_mode() -> bool {
    std::env::args_os().any(|a| a == "--smoke-test")
}
// The installed keyboard check needs the normal UI with an in-memory database.
#[tauri::command]
fn smoke_request() -> Option<serde_json::Value> {
    smoke_mode().then(|| {
        if std::env::args_os().any(|a| a == "--keyboard-test") {
            return serde_json::json!("keyboard");
        }
        let port = std::env::var("NTK_SMOKE_PORT")
            .ok()
            .and_then(|port| port.parse::<u16>().ok())
            .unwrap_or_default();
        serde_json::json!(port)
    })
}
#[tauri::command]
fn smoke_complete(app: tauri::AppHandle, passed: bool) {
    if smoke_mode() {
        app.exit(if passed { 0 } else { 1 });
    }
}
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::{menu::MenuBuilder, tray::TrayIconBuilder};
    let menu = MenuBuilder::new(app)
        .text("show", "開啟 Network Toolkit")
        .text("hide", "隱藏視窗")
        .text("quit", "結束")
        .build()?;
    TrayIconBuilder::new()
        .icon(tauri::include_image!("icons/icon.png"))
        .tooltip("Network Toolkit")
        .menu(&menu)
        .on_menu_event(|app, event| {
            if event.id().as_ref() == "quit" {
                app.exit(0);
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                match event.id().as_ref() {
                    "show" => {
                        let _ = w.show();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                    "hide" => {
                        let _ = w.hide();
                    }
                    _ => (),
                }
            }
        })
        .build(app)?;
    app.manage(menu);
    Ok(())
}
/// Closing the window while a service is monitored hides it to the tray so
/// monitoring keeps running. Without a tray the window could not be reopened,
/// so it closes normally in that case.
fn on_close(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    let app = window.app_handle();
    let tray = app.try_state::<tauri::menu::Menu<tauri::Wry>>().is_some();
    if !tray || !app.state::<history::Monitors>().active() {
        return;
    }
    api.prevent_close();
    let _ = window.hide();
    if !smoke_mode() && !HIDE_NOTICE_SENT.swap(true, Ordering::Relaxed) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let body = if ENGLISH.load(Ordering::Relaxed) {
                "Still monitoring in the background. Open or quit from the tray."
            } else {
                "仍在背景監控，可從系統匣開啟或結束"
            };
            history::send_alert(&app, body).await;
        });
    }
}
fn main() {
    // Keep the process-private in-memory database alive between smoke commands.
    let _smoke_db = smoke_mode().then(|| history::smoke_db().expect("smoke database"));
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            if setup_tray(app).is_err() {
                eprintln!("系統匣無法使用")
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                on_close(window, api)
            }
        })
        .manage(Session {
            generation: watch::channel(0).0,
        })
        .manage(history::Monitors::default())
        .invoke_handler(tauri::generate_handler![
            smoke_request,
            smoke_complete,
            tray_language,
            begin,
            diagnose,
            monitor,
            cancel,
            local,
            cidr,
            path_check,
            developer,
            history::list_services,
            history::save_service,
            history::remove_service,
            history::service_history,
            history::follow,
            history::unfollow,
            history::traffic,
            history::export_history
        ])
        .run(tauri::generate_context!())
        .expect("啟動失敗");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn stale_request_cannot_start_after_stop() {
        let session = Session {
            generation: watch::channel(0).0,
        };
        let old = session.advance();
        let current = session.advance();
        assert!(session
            .run::<()>(old, async { panic!("stale request") })
            .await
            .unwrap_err()
            .contains("Cancelled"));
        assert_eq!(session.run(current, async { Ok(1) }).await, Ok(1));
    }
}
