use crate::Code;
use std::{net::IpAddr, time::Duration};
use tokio::process::Command;
pub(crate) fn command(name: &str) -> Command {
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
    if port.is_some() {
        return connections(port, true).await;
    }
    tokio::time::timeout(
        Duration::from_secs(5),
        tokio::task::spawn_blocking(interfaces),
    )
    .await
    .map_err(|_| "[Timeout] 讀取介面逾時")?
    .map_err(|_| "無法讀取介面")?
}

fn list<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    let values = items.into_iter().map(|v| v.to_string()).collect::<Vec<_>>();
    if values.is_empty() {
        "未提供".into()
    } else {
        values.join(", ")
    }
}

fn interfaces() -> Result<String, String> {
    let mut rows = vec![];
    for iface in netdev::get_interfaces() {
        let addresses = iface.ip_addrs_with_prefix();
        if addresses.is_empty() {
            continue;
        }
        let name = iface.friendly_name.as_ref().unwrap_or(&iface.name);
        let gateway = iface
            .gateway
            .as_ref()
            .map(|gw| {
                list(
                    gw.ipv4
                        .iter()
                        .map(ToString::to_string)
                        .chain(gw.ipv6.iter().map(ToString::to_string)),
                )
            })
            .unwrap_or_else(|| "未提供".into());
        rows.push(format!(
            "{name} · {}\nIP   {}\n閘道 {gateway}\nDNS  {}",
            if iface.is_up() {
                "已啟用"
            } else {
                "未啟用"
            },
            list(addresses),
            list(&iface.dns_servers)
        ));
    }
    if rows.is_empty() {
        return Err("無法讀取網路介面".into());
    }
    Ok(rows.join("\n\n"))
}

#[derive(Clone, Copy)]
enum Format {
    Windows,
    Mac,
    Linux,
}
fn matches_row(line: &str, format: Format, port: Option<u16>, listeners: bool) -> bool {
    let fields: Vec<_> = line.split_whitespace().collect();
    let (address, state, sep) = match format {
        Format::Windows if fields.first() == Some(&"TCP") => (1, 3, ':'),
        Format::Mac if fields.first().is_some_and(|s| s.starts_with("tcp")) => (3, 5, '.'),
        Format::Linux => (3, 0, ':'),
        _ => return false,
    };
    let Some(local) = fields
        .get(address)
        .and_then(|s| s.rsplit_once(sep))
        .and_then(|(_, p)| p.parse::<u16>().ok())
    else {
        return false;
    };
    port.is_none_or(|p| p == local)
        && (!listeners || matches!(fields.get(state), Some(&"LISTEN" | &"LISTENING")))
}

pub async fn connections(port: Option<u16>, listeners: bool) -> Result<String, String> {
    if port == Some(0) {
        return Err("連接埠須介於 1–65535".into());
    }
    let (name, args, format): (&str, &[&str], Format) = if cfg!(windows) {
        ("netstat", &["-ano"], Format::Windows)
    } else if cfg!(target_os = "macos") {
        ("netstat", &["-an", "-p", "tcp"], Format::Mac)
    } else {
        ("ss", &["-antH"], Format::Linux)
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

    let text = String::from_utf8_lossy(&out.stdout);
    let rows = text
        .lines()
        .filter(|line| matches_row(line, format, port, listeners))
        .collect::<Vec<_>>()
        .join("\n");
    if rows.is_empty() {
        Ok(format!(
            "找不到 TCP {} {}紀錄",
            port.map(|p| p.to_string()).unwrap_or_default(),
            if listeners { "監聽" } else { "連線" }
        ))
    } else {
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_local_endpoint() {
        for (format, line) in [
            (Format::Windows, "TCP [::]:8080 [::]:0 LISTENING 123"),
            (Format::Mac, "tcp6 0 0 *.8080 *.* LISTEN"),
            (Format::Linux, "LISTEN 0 0 [::]:8080 [::]:*"),
        ] {
            assert!(matches_row(line, format, Some(8080), true));
            assert!(!matches_row(line, format, Some(80), false));
        }
        let line = "TCP 127.0.0.1:45321 127.0.0.1:80 ESTABLISHED 12";
        assert!(!matches_row(line, Format::Windows, Some(80), false));
        assert!(!matches_row(line, Format::Windows, None, true));
        assert!(matches_row(line, Format::Windows, None, false));
    }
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

#[derive(serde::Serialize)]
pub struct Traffic {
    pub name: String,
    pub rx: String,
    pub tx: String,
}

pub async fn traffic() -> Result<Vec<Traffic>, String> {
    tokio::task::spawn_blocking(|| {
        netdev::get_interfaces()
            .into_iter()
            .filter(|i| i.is_up())
            .filter_map(|i| {
                let s = i.stats?;
                Some(Traffic {
                    name: i.friendly_name.unwrap_or(i.name),
                    rx: s.rx_bytes.to_string(),
                    tx: s.tx_bytes.to_string(),
                })
            })
            .collect()
    })
    .await
    .map_err(|_| "無法讀取介面流量".into())
}
