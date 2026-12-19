use crate::Code;
use std::{net::IpAddr, time::Duration};
use tokio::process::Command;
fn command(name: &str) -> Command {
    let mut cmd = Command::new(name);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.kill_on_drop(true);
    cmd
}
fn reply(windows: bool, ipv6: bool, success: bool, output: &str) -> Result<String, Code> {
    let lower = output.to_ascii_lowercase();
    if [
        "permission denied",
        "operation not permitted",
        "access is denied",
        "權限不足",
        "拒絕存取",
        "权限不够",
        "アクセスが拒否",
    ]
    .iter()
    .any(|msg| lower.contains(msg))
    {
        return Err(Code::PermissionDenied);
    }
    if !success
        && [
            "request timed out",
            "request timeout",
            "要求等候逾時",
            "请求超时",
            "zeitüberschreitung",
        ]
        .iter()
        .any(|msg| lower.contains(msg))
    {
        return Err(Code::Timeout);
    }
    // Windows may exit successfully on ICMP unreachable. Ignore localized
    // summary lines and require a reply marker on the response line.
    let received = lower.lines().any(|line| {
        let compact = line.replace(' ', "");
        if ipv6 {
            (compact.contains("::") || compact.matches(':').count() >= 7)
                && compact
                    .split_once("ms")
                    .is_some_and(|(before, _)| before.ends_with(|c: char| c.is_ascii_digit()))
        } else {
            compact.contains("ttl=")
        }
    });
    if success && (!windows || received) {
        Ok("收到回應".into())
    } else {
        Err(Code::NoReply)
    }
}
pub async fn echo(ip: IpAddr) -> Result<String, Code> {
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
        .map_err(|e| Code::io(e.kind(), Code::ToolFailed))?;
    let output = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    reply(cfg!(windows), ip.is_ipv6(), out.status.success(), &output)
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
            .map_err(|_| "[Timeout] 查詢逾時")?
            .map_err(|e| {
                let code = Code::io(e.kind(), Code::ToolFailed);
                format!("[{code:?}] {name} {}", code.message())
            })?;
        if !out.status.success() {
            return Err(format!("[ToolFailed] {name} 查詢失敗"));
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_ping() {
        assert_eq!(
            reply(true, false, false, "Request timed out."),
            Err(Code::Timeout)
        );
        for body in [
            "回覆自 127.0.0.1: 位元組=32 時間<1ms TTL=128",
            "Antwort von 127.0.0.1: Zeit<1ms TTL=128",
        ] {
            assert!(reply(true, false, true, body).is_ok());
        }
        assert!(reply(true, true, true, "回覆自 ::1: 時間<1ms").is_ok());
        assert!(reply(false, false, true, "64 octets de 127.0.0.1").is_ok());
        assert_eq!(
            reply(true, false, true, "Destination host unreachable."),
            Err(Code::NoReply)
        );
        assert_eq!(
            reply(true, true, true, "回覆自 ::1: 無法連線到目的地主機。"),
            Err(Code::NoReply)
        );
        assert_eq!(
            reply(false, false, false, "ping: socket: Operation not permitted"),
            Err(Code::PermissionDenied)
        );
    }
}
