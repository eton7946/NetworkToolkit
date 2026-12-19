#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use ntk_core::{cancellable, Code, Report, Window};
use std::{future::Future, sync::Mutex, time::Duration};
use tokio::sync::watch;

struct Session {
    generation: watch::Sender<u32>,
    window: Mutex<Window>,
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
    let id = state.advance();
    *state.window.lock().unwrap() = Window::default();
    id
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
async fn sample(
    state: tauri::State<'_, Session>,
    id: u32,
    target: String,
    seconds: u64,
) -> Result<Window, String> {
    let step = state
        .run(
            id,
            ntk_core::sample(&target, Duration::from_secs(seconds.clamp(1, 60))),
        )
        .await?;
    let mut window = state.window.lock().unwrap();
    if *state.generation.borrow() != id {
        return Err(Code::Cancelled.message().into());
    }
    window.record(step);
    Ok(window.clone())
}
#[tauri::command]
async fn local(
    state: tauri::State<'_, Session>,
    id: u32,
    port: Option<u16>,
) -> Result<String, String> {
    state.run(id, ntk_core::local(port)).await
}
fn main() {
    tauri::Builder::default()
        .manage(Session {
            generation: watch::channel(0).0,
            window: Mutex::default(),
        })
        .invoke_handler(tauri::generate_handler![
            begin, diagnose, sample, cancel, local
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
            window: Mutex::default(),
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
