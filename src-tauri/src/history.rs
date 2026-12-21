use ntk_core::{Family, Mode, Plan, Report, Status};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
#[cfg(not(windows))]
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Notify;

#[derive(Serialize)]
pub struct Favorite {
    id: i64,
    origin: String,
    mode: String,
    interval: u32,
    total: i64,
    passed: i64,
}
#[derive(Serialize)]
pub struct Entry {
    time: i64,
    ok: bool,
    ms: i64,
    status: Option<u16>,
}

fn directory(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "無法取得應用程式目錄")?;
    std::fs::create_dir_all(&dir).map_err(|_| "無法建立資料目錄")?;
    Ok(dir)
}
fn db_error(_: rusqlite::Error) -> String {
    "無法讀寫本機歷史資料庫".into()
}
fn init(db: Connection) -> rusqlite::Result<Connection> {
    db.execute_batch("PRAGMA foreign_keys=ON;
 CREATE TABLE IF NOT EXISTS favorites(
 id INTEGER PRIMARY KEY AUTOINCREMENT, origin TEXT NOT NULL, mode TEXT NOT NULL,
 interval INTEGER NOT NULL CHECK(interval BETWEEN 5 AND 3600), UNIQUE(origin,mode));
 CREATE TABLE IF NOT EXISTS history(
 id INTEGER PRIMARY KEY, service INTEGER NOT NULL REFERENCES favorites(id) ON DELETE CASCADE,
 time INTEGER NOT NULL DEFAULT(unixepoch()), ok INTEGER NOT NULL, ms INTEGER NOT NULL,status INTEGER);
 CREATE INDEX IF NOT EXISTS history_service ON history(service,id);")?;
    Ok(db)
}
pub fn smoke_db() -> rusqlite::Result<Connection> {
    init(Connection::open("file:ntk-smoke?mode=memory&cache=shared")?)
}
fn open(app: &AppHandle) -> Result<Connection, String> {
    if super::smoke_mode() {
        return smoke_db().map_err(db_error);
    }
    Connection::open(directory(app)?.join("services.sqlite3"))
        .and_then(init)
        .map_err(db_error)
}
fn favorites(db: &Connection) -> rusqlite::Result<Vec<Favorite>> {
    let mut stmt = db.prepare(
        "SELECT f.id,f.origin,f.mode,f.interval,count(h.id),coalesce(sum(h.ok),0)
 FROM favorites f LEFT JOIN history h ON f.id=h.service GROUP BY f.id ORDER BY f.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Favorite {
            id: r.get(0)?,
            origin: r.get(1)?,
            mode: r.get(2)?,
            interval: r.get(3)?,
            total: r.get(4)?,
            passed: r.get(5)?,
        })
    })?;
    rows.collect()
}
fn history(db: &Connection, id: i64) -> rusqlite::Result<Vec<Entry>> {
    let mut stmt =
        db.prepare("SELECT time,ok,ms,status FROM history WHERE service=? ORDER BY id DESC")?;
    let rows = stmt.query_map([id], |r| {
        Ok(Entry {
            time: r.get(0)?,
            ok: r.get(1)?,
            ms: r.get(2)?,
            status: r.get(3)?,
        })
    })?;
    rows.collect()
}
fn save(
    db: &Connection,
    target: &str,
    port: Option<u16>,
    mode: &str,
    interval: u32,
) -> Result<i64, String> {
    if !matches!(mode, "http" | "tls" | "tcp") || !(5..=3600).contains(&interval) {
        return Err("請選擇服務並設定 5 至 3600 秒間隔".into());
    }
    let origin = ntk_core::service_origin(target, port)?;
    db.query_row(
        "INSERT INTO favorites(origin,mode,interval) VALUES(?,?,?)
 ON CONFLICT(origin,mode) DO UPDATE SET interval=excluded.interval RETURNING id",
        params![origin, mode, interval],
        |r| r.get(0),
    )
    .map_err(db_error)
}
fn record(db: &mut Connection, id: i64, report: &Report) -> rusqlite::Result<bool> {
    let ok = !report.steps.iter().any(|s| s.status == Status::Failed);
    let status = report.steps.iter().find_map(|s| s.http_status);
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO history(service,ok,ms,status) VALUES(?,?,?,?)",
        params![id, ok, report.ms as i64, status],
    )?;
    tx.execute("DELETE FROM history WHERE service=?1 AND id IN (SELECT id FROM history WHERE service=?1 ORDER BY id DESC LIMIT -1 OFFSET 1000)",[id])?;
    tx.commit()?;
    Ok(ok)
}

#[tauri::command]
pub async fn list_services(app: AppHandle) -> Result<Vec<Favorite>, String> {
    favorites(&open(&app)?).map_err(db_error)
}
#[tauri::command]
pub async fn save_service(
    app: AppHandle,
    target: String,
    port: Option<u16>,
    mode: String,
    interval: u32,
) -> Result<i64, String> {
    save(&open(&app)?, &target, port, &mode, interval)
}
#[tauri::command]
pub async fn remove_service(
    app: AppHandle,
    monitors: tauri::State<'_, Monitors>,
    service: i64,
) -> Result<(), String> {
    monitors.stop(service);
    open(&app)?
        .execute("DELETE FROM favorites WHERE id=?", [service])
        .map_err(db_error)?;
    Ok(())
}
#[tauri::command]
pub async fn service_history(app: AppHandle, service: i64) -> Result<Vec<Entry>, String> {
    history(&open(&app)?, service).map_err(db_error)
}
#[tauri::command]
pub async fn traffic() -> Result<Vec<ntk_core::Traffic>, String> {
    ntk_core::traffic().await
}

// The plugin dispatches asynchronously on Windows and discards the OS result.
// Use our own app identity and propagate submission failures to the UI.
#[cfg(windows)]
pub(crate) async fn send_alert(app: &AppHandle, body: &'static str) -> bool {
    let id = app.config().identifier.clone();
    tokio::task::spawn_blocking(move || {
        notify_rust::Notification::new()
            .app_id(&id)
            .summary("Network Toolkit")
            .body(body)
            .show()
            .is_ok()
    })
    .await
    .unwrap_or(false)
}
#[cfg(not(windows))]
pub(crate) async fn send_alert(app: &AppHandle, body: &'static str) -> bool {
    app.notification()
        .builder()
        .title("Network Toolkit")
        .body(body)
        .show()
        .is_ok()
}

/// Background service monitors, keyed by favorite id. They are independent of
/// the foreground `Session`, so diagnostics and tools never cancel them.
#[derive(Default)]
pub struct Monitors(Mutex<HashMap<i64, Arc<Notify>>>);
impl Monitors {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Arc<Notify>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn register(&self, service: i64) -> Result<Arc<Notify>, String> {
        let mut map = self.lock();
        if map.contains_key(&service) {
            return Err("此服務已在監控中".into());
        }
        let stop = Arc::new(Notify::new());
        map.insert(service, stop.clone());
        Ok(stop)
    }
    fn release(&self, service: i64, stop: &Arc<Notify>) {
        let mut map = self.lock();
        if map.get(&service).is_some_and(|s| Arc::ptr_eq(s, stop)) {
            map.remove(&service);
        }
    }
    /// Returns whether a monitor was running for this service.
    pub fn stop(&self, service: i64) -> bool {
        self.lock().get(&service).map(|s| s.notify_one()).is_some()
    }
    pub fn active(&self) -> bool {
        !self.lock().is_empty()
    }
}
/// Unregisters a monitor even when the webview drops the command future.
struct Registration<'a> {
    monitors: &'a Monitors,
    service: i64,
    stop: Arc<Notify>,
}
impl Drop for Registration<'_> {
    fn drop(&mut self) {
        self.monitors.release(self.service, &self.stop)
    }
}

#[derive(Serialize)]
pub struct Update {
    delivered: bool,
    changed: bool,
    ok: bool,
}

fn transition(previous: Option<bool>, ok: bool) -> bool {
    previous.is_some_and(|p| p != ok)
}

#[tauri::command]
pub async fn follow(
    app: AppHandle,
    monitors: tauri::State<'_, Monitors>,
    service: i64,
    notify: bool,
    english: Option<bool>,
    updates: tauri::ipc::Channel<Update>,
) -> Result<(), String> {
    let item = favorites(&open(&app)?)
        .map_err(db_error)?
        .into_iter()
        .find(|s| s.id == service)
        .ok_or("找不到收藏")?;
    let mode = item.mode.parse::<Mode>()?;
    if mode == Mode::All {
        return Err("服務類型錯誤".into());
    }
    let plan = Plan {
        mode,
        family: Family::Auto,
    };
    let registration = Registration {
        monitors: &monitors,
        service,
        stop: monitors.register(service)?,
    };
    ntk_core::cancellable(registration.stop.notified(), async {
        let mut previous = None;
        loop {
            let report = plan.run(&item.origin, None, Duration::from_secs(5)).await?;
            let ok = record(&mut open(&app)?, service, &report).map_err(db_error)?;
            let mut delivered = true;
            let changed = transition(previous, ok);
            if notify && changed {
                let body = match (english.unwrap_or(false), ok) {
                    (true, true) => "Service recovered",
                    (true, false) => "Service check failed",
                    (false, true) => "監控服務已恢復",
                    (false, false) => "監控服務檢查失敗",
                };
                delivered = send_alert(&app, body).await;
            }
            previous = Some(ok);
            updates
                .send(Update {
                    delivered,
                    changed,
                    ok,
                })
                .map_err(|_| "監控通道已關閉")?;
            tokio::time::sleep(Duration::from_secs(item.interval.into())).await;
        }
    })
    .await
    .map_err(|code| format!("[{code:?}] {}", code.message()))?
}
#[tauri::command]
pub fn unfollow(monitors: tauri::State<'_, Monitors>, service: i64) -> bool {
    monitors.stop(service)
}

fn render(entries: &[Entry], format: &str) -> Result<String, String> {
    match format {
        "json" => serde_json::to_string_pretty(entries).map_err(|_| "JSON 匯出失敗".into()),
        "csv" | "html" => {
            let html = format == "html";
            let mut out = if html {
                "<!DOCTYPE html><meta charset=utf-8><title>Network Toolkit</title><table><tr><th>Unix time</th><th>OK</th><th>ms</th><th>HTTP</th></tr>".to_owned()
            } else {
                "time,ok,ms,status\r\n".to_owned()
            };
            for e in entries {
                let fields = [
                    e.time.to_string(),
                    e.ok.to_string(),
                    e.ms.to_string(),
                    e.status.map(|s| s.to_string()).unwrap_or_default(),
                ];
                if html {
                    out += &format!("<tr><td>{}</td></tr>", fields.join("</td><td>"))
                } else {
                    out += &fields.join(",");
                    out += "\r\n"
                }
            }
            if html {
                out += "</table>"
            }
            Ok(out)
        }
        _ => Err("未知匯出格式".into()),
    }
}
#[tauri::command]
pub async fn export_history(
    app: AppHandle,
    service: i64,
    format: String,
) -> Result<String, String> {
    let text = render(&history(&open(&app)?, service).map_err(db_error)?, &format)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dest = directory(&app)?.join(format!("history-{stamp}.{format}"));
    std::fs::File::create_new(&dest)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|_| "無法寫入匯出檔案")?;
    Ok(dest.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn monitors_are_independent_and_release_on_drop() {
        let monitors = Monitors::default();
        let a = monitors.register(1).unwrap();
        assert!(monitors.register(1).is_err());
        let b = monitors.register(2).unwrap();
        assert!(monitors.stop(1));
        // A stop sent before the monitor awaits it is still delivered.
        a.notified().await;
        drop(Registration {
            monitors: &monitors,
            service: 1,
            stop: a,
        });
        assert!(!monitors.stop(1) && monitors.active());
        // A stale registration must not remove a newer monitor for the same id.
        let newer = monitors.register(1).unwrap();
        monitors.release(1, &b);
        assert!(monitors.stop(1));
        drop(Registration {
            monitors: &monitors,
            service: 1,
            stop: newer,
        });
        drop(Registration {
            monitors: &monitors,
            service: 2,
            stop: b,
        });
        assert!(!monitors.active());
    }
    #[test]
    fn only_changes_notify() {
        assert!(!transition(None, false));
        assert!(!transition(Some(false), false));
        assert!(transition(Some(false), true));
        assert!(transition(Some(true), false));
    }
    #[test]
    fn privacy_retention_and_cascade() {
        let mut db = init(Connection::open_in_memory().unwrap()).unwrap();
        for bad in [
            "https://user:secret@localhost",
            "localhost/token",
            "localhost?token=secret",
            "localhost#private",
        ] {
            assert!(save(&db, bad, None, "http", 15).is_err())
        }
        let id = save(&db, "localhost", Some(443), "http", 15).unwrap();
        assert_eq!(
            id,
            save(&db, "https://localhost", None, "http", 20).unwrap()
        );
        db.execute("INSERT INTO history(service,ok,ms) VALUES(?,0,2)", [id])
            .unwrap();
        let report = Report {
            steps: vec![],
            text: "sensitive".into(),
            ms: 7,
        };
        for _ in 0..1000 {
            record(&mut db, id, &report).unwrap();
        }
        let f = &favorites(&db).unwrap()[0];
        assert_eq!((f.interval, f.passed, f.total), (20, 1000, 1000));
        let entries = history(&db, id).unwrap();
        for format in ["csv", "html", "json"] {
            let text = render(&entries, format).unwrap();
            assert!(
                text.contains("true") && !text.contains("localhost") && !text.contains("sensitive")
            );
        }
        assert!(render(&entries, "../x").is_err());
        db.execute("DELETE FROM favorites WHERE id=?", [id])
            .unwrap();
        assert!(history(&db, id).unwrap().is_empty());
    }
}
