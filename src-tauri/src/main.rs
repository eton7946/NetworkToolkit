#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use ntk_core::{cancellable, Report, Window};
use std::{future::Future, time::Duration};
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
fn main() {
    tauri::Builder::default()
        .manage(Session {
            generation: watch::channel(0).0,
        })
        .invoke_handler(tauri::generate_handler![
            begin, diagnose, monitor, cancel, local, cidr, path_check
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
