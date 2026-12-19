#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use ntk_core::{Report, Step};
use std::time::Duration;
use tokio::sync::watch;
type Cancel = watch::Sender<()>;
#[tauri::command]
fn cancel(state: tauri::State<'_, Cancel>) {
    state.send_replace(());
}
#[tauri::command]
async fn diagnose(
    state: tauri::State<'_, Cancel>,
    target: String,
    port: Option<u16>,
    seconds: u64,
) -> Result<Report, String> {
    let mut stop = state.subscribe();
    tokio::select! {
    _=stop.changed()=>Err("已取消".into()),
    r=ntk_core::diagnose(&target,port,Duration::from_secs(seconds.clamp(1,60)))=>r
    }
}
#[tauri::command]
async fn sample(
    state: tauri::State<'_, Cancel>,
    target: String,
    seconds: u64,
) -> Result<Step, String> {
    let mut stop = state.subscribe();
    tokio::select! {
    _=stop.changed()=>Err("已取消".into()),
    r=ntk_core::sample(&target,Duration::from_secs(seconds.clamp(1,60)))=>r
    }
}
#[tauri::command]
async fn local(port: Option<u16>) -> Result<String, String> {
    ntk_core::local(port).await
}
fn main() {
    tauri::Builder::default()
        .manage(watch::channel(()).0)
        .invoke_handler(tauri::generate_handler![diagnose, sample, cancel, local])
        .run(tauri::generate_context!())
        .expect("啟動失敗");
}
