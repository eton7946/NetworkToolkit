use super::*;
use hickory_proto::{
    op::{Message, MessageType, Query, ResponseCode},
    rr::{Name, RecordType},
};
use std::net::SocketAddr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UdpSocket,
};

fn question(target: &str, kind: &str) -> Result<Query, String> {
    let kind = match kind.to_ascii_uppercase().as_str() {
        "A" => RecordType::A,
        "AAAA" => RecordType::AAAA,
        "NS" => RecordType::NS,
        "MX" => RecordType::MX,
        "CNAME" => RecordType::CNAME,
        "TXT" => RecordType::TXT,
        "PTR" => RecordType::PTR,
        "SOA" => RecordType::SOA,
        "SRV" => RecordType::SRV,
        _ => return Err("未知記錄類型".into()),
    };
    let mut name = if kind == RecordType::PTR {
        Name::from(target.parse::<IpAddr>().map_err(|_| "PTR 請輸入單一 IP")?)
    } else {
        if target.is_empty() || target.contains(|c: char| c.is_whitespace() || "/:@*\\".contains(c))
        {
            return Err("請輸入單一網域".into());
        }
        Name::from_utf8(target).map_err(|_| "無效網域")?
    };
    name.set_fqdn(true);
    Ok(Query::query(name, kind))
}

fn decode(data: &[u8], request: &Message) -> Result<Message, &'static str> {
    let m = Message::from_vec(data).map_err(|_| "Malformed")?;
    if m.message_type() != MessageType::Response
        || m.id() != request.id()
        || m.queries() != request.queries()
    {
        return Err("Mismatch");
    }
    Ok(m)
}

async fn exchange(addr: SocketAddr, q: Query) -> Result<Message, &'static str> {
    let mut req = Message::new();
    req.set_id(rand::random())
        .set_recursion_desired(true)
        .add_query(q);
    let bytes = req.to_vec().map_err(|_| "Malformed")?;
    let socket = UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await
    .map_err(|_| "SocketError")?;
    socket.connect(addr).await.map_err(|_| "ConnectFailed")?;
    socket.send(&bytes).await.map_err(|_| "SendFailed")?;
    let mut buf = vec![0; 65535];
    let len = socket.recv(&mut buf).await.map_err(|_| "ReceiveFailed")?;
    let answer = decode(&buf[..len], &req)?;
    if !answer.truncated() {
        return Ok(answer);
    }
    let mut tcp = TcpStream::connect(addr)
        .await
        .map_err(|_| "ConnectFailed")?;
    tcp.write_u16(bytes.len() as u16)
        .await
        .map_err(|_| "SendFailed")?;
    tcp.write_all(&bytes).await.map_err(|_| "SendFailed")?;
    let len = tcp.read_u16().await.map_err(|_| "ReceiveFailed")? as usize;
    tcp.read_exact(&mut buf[..len])
        .await
        .map_err(|_| "ReceiveFailed")?;
    let answer = decode(&buf[..len], &req)?;
    if answer.truncated() {
        Err("Truncated")
    } else {
        Ok(answer)
    }
}

async fn lookup(addr: SocketAddr, q: Query, limit: Duration, redact: bool) -> (String, bool) {
    let start = Instant::now();
    let result = timeout(limit, exchange(addr, q))
        .await
        .unwrap_or(Err("Timeout"));
    let mut line = format!(
        "{} · {} ms",
        if redact {
            "DNS".into()
        } else {
            addr.to_string()
        },
        start.elapsed().as_millis()
    );
    match result {
        Err(e) => (format!("{line} · {e}"), false),
        Ok(m) => {
            line += &format!(" · {:?} · {} 筆", m.response_code(), m.answers().len());
            for r in m.answers() {
                line += &format!("\n{} · TTL {} s", r.record_type(), r.ttl());
                if !redact {
                    line += &format!(" · {} {}", r.name(), r.data()).replace(char::is_control, " ")
                }
            }
            (line, m.response_code() == ResponseCode::NoError)
        }
    }
}

fn server(s: &str) -> Result<SocketAddr, String> {
    let addr = s
        .trim()
        .parse::<IpAddr>()
        .map(|ip| SocketAddr::new(ip, 53))
        .or_else(|_| s.trim().parse::<SocketAddr>())
        .map_err(|_| "DNS 伺服器請輸入 IP 或 IP:埠")?;
    if addr.port() == 0 || addr.ip().is_unspecified() || addr.ip().is_multicast() {
        return Err("無效 DNS 伺服器".into());
    }
    Ok(addr)
}

pub async fn dns(
    target: &str,
    kind: &str,
    servers: &str,
    limit: Duration,
    redact: bool,
) -> Result<String, String> {
    let q = question(target.trim(), kind)?;
    let mut addresses = if servers.trim().is_empty() {
        let ip = timeout(
            limit,
            tokio::task::spawn_blocking(|| {
                netdev::get_interfaces()
                    .into_iter()
                    .filter(|i| i.is_up())
                    .flat_map(|i| i.dns_servers)
                    .find(|ip| !ip.is_unspecified() && !ip.is_multicast())
            }),
        )
        .await
        .map_err(|_| "Timeout")?
        .map_err(|_| "DNS 設定讀取失敗")?
        .ok_or("找不到 DNS，請指定伺服器")?;
        vec![SocketAddr::new(ip, 53)]
    } else {
        servers
            .split(',')
            .map(server)
            .collect::<Result<Vec<_>, _>>()?
    };
    if addresses.len() > 2 {
        return Err("最多比較兩台 DNS".into());
    }
    let first = lookup(addresses.remove(0), q.clone(), limit, redact);
    let (text, ok) = if let Some(addr) = addresses.pop() {
        let ((a, x), (b, y)) = tokio::join!(first, lookup(addr, q, limit, redact));
        (format!("1 · {a}\n\n2 · {b}"), x && y)
    } else {
        first.await
    };
    if ok {
        Ok(text)
    } else {
        Err(text)
    }
}

fn hops(raw: &str, redact: bool) -> String {
    raw.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let hop = parts.next()?.parse::<u8>().ok()?;
            if !(1..=20).contains(&hop) {
                return None;
            }
            if !redact {
                return Some(line.trim().to_owned());
            }
            let addr = parts
                .filter_map(|s| s.trim_matches(['(', ')']).parse::<IpAddr>().ok())
                .next();
            Some(format!(
                "{hop} · {}",
                if addr.is_some() {
                    "位址已遮蔽"
                } else {
                    "—"
                }
            ))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub async fn trace(target: &str, limit: Duration, redact: bool) -> Result<String, String> {
    let (_, host) = parse(target)?;
    timeout(limit, async {
        let ip = match host.parse() {
            Ok(ip) => ip,
            Err(_) => resolve(&host).await.map_err(|_| "DnsFailed")?,
        };
        let tool = if cfg!(windows) {
            "tracert"
        } else if cfg!(target_os = "macos") && ip.is_ipv6() {
            "traceroute6"
        } else {
            "traceroute"
        };
        let mut cmd = platform::command(tool);
        if cfg!(windows) {
            cmd.args(["-d", "-h", "20", "-w", "700"]);
        } else {
            cmd.args(["-n", "-m", "20", "-q", "1", "-w", "1"]);
        }
        let out = cmd
            .arg(ip.to_string())
            .output()
            .await
            .map_err(|e| format!("[{:?}] {tool}", Code::io(e.kind(), Code::ToolFailed)))?;
        let rows = hops(&String::from_utf8_lossy(&out.stdout), redact);
        if !out.status.success() || rows.is_empty() {
            Err(format!("[ToolFailed] {tool}"))
        } else {
            Ok(rows)
        }
    })
    .await
    .map_err(|_| "[Timeout] 路由追蹤逾時")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_proto::rr::{RData, Record};
    #[tokio::test]
    async fn compare_local_and_redact() {
        let mut servers = vec![];
        for _ in 0..2 {
            let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            servers.push(sock.local_addr().unwrap().to_string());
            tokio::spawn(async move {
                for _ in 0..2 {
                    let mut buf = [0; 512];
                    let (len, from) = sock.recv_from(&mut buf).await.unwrap();
                    let mut msg = Message::from_vec(&buf[..len]).unwrap();
                    let name = msg.queries()[0].name().clone();
                    msg.set_message_type(MessageType::Response)
                        .add_answer(Record::from_rdata(
                            name,
                            42,
                            RData::from("192.0.2.3".parse::<IpAddr>().unwrap()),
                        ));
                    sock.send_to(&msg.to_vec().unwrap(), from).await.unwrap();
                }
            });
        }
        for redact in [false, true] {
            let s = dns(
                "private.test",
                "A",
                &servers.join(","),
                Duration::from_secs(2),
                redact,
            )
            .await
            .unwrap();
            assert_eq!(s.matches("TTL 42").count(), 2);
            for secret in ["192.0.2.3", "private", "127.0.0.1"] {
                assert_eq!(s.contains(secret), !redact)
            }
        }
    }
    #[test]
    fn reverse_and_mask() {
        assert_eq!(
            question("192.0.2.1", "PTR").unwrap().name().to_string(),
            "1.2.0.192.in-addr.arpa."
        );
        assert!(question("::1", "PTR")
            .unwrap()
            .name()
            .to_string()
            .ends_with("ip6.arpa."));
        assert!(question("host/24", "A").is_err());
        assert!(server("host:53").is_err());
        let s = hops(
            "trace private\n 1 1 ms 192.0.2.1\n 2 private (::1) 2 ms",
            true,
        );
        assert_eq!(s.matches("位址已遮蔽").count(), 2);
        assert!(!s.contains("private"));
    }
}
