use std::{net::IpAddr, time::Duration};
use tokio::process::Command;
fn command(name: &str) -> Command {
    let mut cmd = Command::new(name);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.kill_on_drop(true);
    cmd
}
pub async fn echo(ip: IpAddr) -> Result<String, String> {
    let utility = if cfg!(target_os = "macos") && ip.is_ipv6() {
        "ping6"
    } else {
        "ping"
    };
    let count = if cfg!(windows) { "-n" } else { "-c" };
    let out = command(utility)
        .args([count, "1", &ip.to_string()])
        .output()
        .await
        .map_err(|_| "無法執行 ping")?;
    let reply = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && (!cfg!(windows) || ip.is_ipv6() || reply.contains("TTL=")) {
        Ok("收到回應".into())
    } else {
        Err("未收到回應".into())
    }
}

pub async fn local(port: Option<u16>) -> Result<String, String> {
    if let Some(port) = port {
        let (name, args): (&str, &[&str]) = if cfg!(windows) {
            ("netstat", &["-ano", "-p", "tcp"])
        } else if cfg!(target_os = "macos") {
            ("netstat", &["-an", "-p", "tcp"])
        } else {
            ("ss", &["-lntH"])
        };
        let out = tokio::time::timeout(Duration::from_secs(5), command(name).args(args).output())
            .await
            .map_err(|_| "查詢逾時")?
            .map_err(|_| format!("無法執行 {name}"))?;
        if !out.status.success() {
            return Err(format!("{name} 查詢失敗"));
        }
        let index = if cfg!(windows) { 1 } else { 3 };
        let suffix = format!(
            "{}{port}",
            if cfg!(target_os = "macos") { '.' } else { ':' }
        );
        let text = String::from_utf8_lossy(&out.stdout);
        let rows = text
            .lines()
            .filter(|line| {
                (name == "ss" || line.contains("LISTEN"))
                    && line
                        .split_whitespace()
                        .nth(index)
                        .is_some_and(|v| v.ends_with(&suffix))
            })
            .collect::<Vec<_>>()
            .join("\n");
        return Ok(if rows.is_empty() {
            format!("找不到 TCP {port} 監聽紀錄")
        } else {
            rows
        });
    }
    let interfaces = if_addrs::get_if_addrs().map_err(|_| "無法讀取網路介面")?;
    Ok(interfaces
        .iter()
        .map(|i| format!("{}    {}", i.name, i.ip()))
        .collect::<Vec<_>>()
        .join("\n"))
}
