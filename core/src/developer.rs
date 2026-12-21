use super::*;
use futures_util::{SinkExt, StreamExt};
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue},
    Method,
};
use serde::Deserialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio_tungstenite::{
    client_async_with_config,
    tungstenite::{protocol::WebSocketConfig, Message},
};

pub const LIMIT: usize = 1024 * 1024;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub url: String,
    pub method: String,
    pub headers: String,
    pub body: String,
}

fn endpoint(raw: &str, ws: bool) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "網址格式錯誤")?;
    let valid = if ws {
        matches!(url.scheme(), "ws" | "wss")
    } else {
        matches!(url.scheme(), "http" | "https")
    };
    if !valid
        || url.host().is_none()
        || url.port() == Some(0)
        || url.password().is_some()
        || !url.username().is_empty()
        || url.fragment().is_some()
        || raw.contains(char::is_whitespace)
        || raw.contains('\\')
    {
        return Err("請使用完整網址，不可包含帳密或片段".into());
    }
    Ok(url)
}

fn fields(input: &str) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    for line in input.lines().filter(|s| !s.trim().is_empty()) {
        let (key, value) = line.split_once(':').ok_or("每行請填入標頭名稱與值")?;
        let key = HeaderName::from_bytes(key.trim().as_bytes()).map_err(|_| "標頭名稱無效")?;
        if matches!(
            key.as_str(),
            "host"
                | "content-length"
                | "transfer-encoding"
                | "connection"
                | "upgrade"
                | "proxy-authorization"
                | "trailer"
                | "te"
        ) {
            return Err("此連線標頭由程式管理".into());
        }
        let mut value = HeaderValue::from_str(value.trim()).map_err(|_| "標頭值無效")?;
        value.set_sensitive(true);
        headers.try_append(key, value).map_err(|_| "標頭過多")?;
    }
    Ok(headers)
}

async fn http(input: Input) -> Result<String, String> {
    let url = endpoint(&input.url, false)?;
    let method = match input.method.as_str() {
        "GET" | "" => Method::GET,
        "HEAD" => Method::HEAD,
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "PATCH" => Method::PATCH,
        "DELETE" => Method::DELETE,
        "OPTIONS" => Method::OPTIONS,
        _ => return Err("不支援此 HTTP 方法".into()),
    };
    let headers = fields(&input.headers)?;
    let client = tokio::task::spawn_blocking(|| {
        reqwest::Client::builder()
            .no_proxy()
            .user_agent(service::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
    })
    .await
    .map_err(|_| "無法建立 HTTP 客戶端")?
    .map_err(|_| "系統信任根載入失敗")?;
    let mut response = client
        .request(method, url)
        .headers(headers)
        .body(input.body)
        .send()
        .await
        .map_err(|_| "HTTP 請求失敗，請檢查網址、連線或 TLS")?;
    let status = response.status();
    let mut text = format!("HTTP {status}\n");
    for name in ["content-type", "content-length", "date", "cache-control"] {
        if let Some(v) = response.headers().get(name).and_then(|v| v.to_str().ok()) {
            text += &format!("{name}: {v}\n")
        }
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "讀取回應失敗")? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err("HTTP 回應超過 1 MiB".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    text += &format!("{} B\n\n{}", bytes.len(), String::from_utf8_lossy(&bytes));
    Ok(text)
}

async fn exchange(
    io: impl AsyncRead + AsyncWrite + Unpin,
    url: &Url,
    body: String,
) -> Result<String, String> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(LIMIT))
        .max_frame_size(Some(LIMIT));
    let (mut ws, _) = client_async_with_config(url.as_str(), io, Some(config))
        .await
        .map_err(|_| "WebSocket 交握失敗")?;
    if !body.is_empty() {
        ws.send(Message::Text(body.into()))
            .await
            .map_err(|_| "傳送失敗")?
    }
    while let Some(frame) = ws.next().await {
        let result = match frame.map_err(|_| "接收失敗或超過 1 MiB")? {
            Message::Text(text) => format!("WebSocket · {} B\n{text}", text.len()),
            Message::Binary(bytes) => format!("WebSocket · 二進位 {} B", bytes.len()),
            Message::Ping(_) => {
                ws.flush().await.map_err(|_| "無法傳送 Pong")?;
                continue;
            }
            Message::Close(_) => break,
            _ => continue,
        };
        let _ = ws.close(None).await;
        return Ok(result);
    }
    Err("伺服器已關閉連線，未收到資料".into())
}

async fn websocket(input: Input) -> Result<String, String> {
    let url = endpoint(&input.url, true)?;
    if !input.headers.is_empty() || !input.method.is_empty() {
        return Err("WebSocket 只接受網址與文字".into());
    }
    let host = url.host_str().ok_or("缺少主機")?.trim_matches(['[', ']']);
    let stream = TcpStream::connect((host, url.port_or_known_default().ok_or("缺少埠")?))
        .await
        .map_err(|_| "無法建立 TCP 連線")?;
    if url.scheme() == "wss" {
        let cfg = tokio::task::spawn_blocking(service::system_config)
            .await
            .map_err(|_| "系統信任根載入失敗")?
            .map_err(Code::message)?;
        let (tls, _) = service::handshake(stream, host, cfg)
            .await
            .map_err(Code::message)?;
        exchange(tls, &url, input.body).await
    } else {
        exchange(stream, &url, input.body).await
    }
}

fn convert(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    let ip = if let Ok(ip) = s.parse::<IpAddr>() {
        ip
    } else {
        let (v6, digits) = if let Some(d) = s.strip_prefix("v6:") {
            (true, d)
        } else {
            (false, s)
        };
        let (radix, digits) = if let Some(n) = digits.strip_prefix("0x") {
            (16, n)
        } else if let Some(n) = digits.strip_prefix("0b") {
            (2, n)
        } else {
            (10, digits)
        };
        let n = u128::from_str_radix(digits, radix).map_err(|_| "IP 或整數格式錯誤")?;
        if v6 || n > u32::MAX as u128 {
            IpAddr::V6(n.into())
        } else {
            IpAddr::V4((n as u32).into())
        }
    };
    let (n, width) = match ip {
        IpAddr::V4(v) => (u32::from(v) as u128, 32),
        IpAddr::V6(v) => (u128::from(v), 128),
    };
    Ok(format!(
        "{ip}\n{n}\n0x{n:0w$x}\n0b{n:0width$b}",
        w = width / 4
    ))
}

async fn local_view(kind: &str) -> Result<String, String> {
    if kind == "hosts" {
        #[cfg(windows)]
        let path = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("缺少系統目錄")?)
            .join(r"System32\drivers\etc\hosts");
        #[cfg(not(windows))]
        let path = "/etc/hosts";
        let mut data = vec![];
        tokio::fs::File::open(path)
            .await
            .map_err(|_| "無法開啟 Hosts")?
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .await
            .map_err(|_| "無法讀取 Hosts")?;
        if data.len() > LIMIT {
            return Err("Hosts 超過 1 MiB".into());
        }
        return Ok(String::from_utf8_lossy(&data).into_owned());
    }
    let commands: &[(&str, &[&str])] = match kind {
        "routes" if cfg!(windows) => &[("route", &["print"])],
        "arp" if cfg!(windows) => &[("arp", &["-a"])],
        "routes" if cfg!(target_os = "macos") => &[("netstat", &["-rn"])],
        "arp" if cfg!(target_os = "macos") => &[("arp", &["-an"])],
        "routes" => &[
            ("ip", &["-4", "route", "show"]),
            ("ip", &["-6", "route", "show"]),
        ],
        "arp" => &[("ip", &["-4", "neigh", "show"])],
        _ => return Err("不支援此工具".into()),
    };
    let mut result = String::new();
    for (tool, args) in commands {
        let out = platform::command(tool)
            .args(*args)
            .output()
            .await
            .map_err(|e| format!("[{:?}] {tool}", Code::io(e.kind(), Code::ToolFailed)))?;
        if !out.status.success() {
            return Err(format!("[ToolFailed] {tool}"));
        }
        result += &String::from_utf8_lossy(&out.stdout);
    }
    Ok(result)
}

// Indenting deeply nested arrays can expand a small input by hundreds of times.
#[derive(Default)]
struct JsonOutput(Vec<u8>);
impl std::io::Write for JsonOutput {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > 4 * LIMIT - self.0.len() {
            return Err(std::io::Error::other("JSON output limit"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn format_json(body: &str, pretty: bool) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("JSON 格式錯誤，第 {} 行第 {} 欄", e.line(), e.column()))?;
    let mut out = JsonOutput::default();
    if pretty {
        serde_json::to_writer_pretty(&mut out, &value)
    } else {
        serde_json::to_writer(&mut out, &value)
    }
    .map_err(|_| "JSON 匯出失敗或超過 4 MiB")?;
    String::from_utf8(out.0).map_err(|_| "JSON 編碼無效".into())
}

pub async fn run(kind: &str, input: Input, limit: Duration) -> Result<String, String> {
    if input.headers.len() > 16384 || input.url.len() > 8192 || input.body.len() > LIMIT {
        return Err("輸入過長".into());
    }
    let result = timeout(limit, async {
        match kind {
            "http" => http(input).await,
            "ws" => websocket(input).await,
            "json" | "compact" => format_json(&input.body, kind == "json"),
            "ip" => convert(&input.body),
            _ => local_view(kind).await,
        }
    })
    .await
    .map_err(|_| "[Timeout] 工具執行逾時")??;
    // Treat responses as text even on terminals that support escape sequences.
    Ok(result
        .chars()
        .map(|c| {
            if c.is_control() && !matches!(c, '\n' | '\t') {
                ' '
            } else {
                c
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{io::AsyncWriteExt, net::TcpListener};
    const WAIT: Duration = Duration::from_secs(3);

    #[tokio::test]
    async fn post_and_redirect_privacy() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/test?q=private", server.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut stream, _) = server.accept().await.unwrap();
            let mut bytes = vec![];
            while !bytes.ends_with(b"hello") {
                bytes.push(stream.read_u8().await.unwrap())
            }
            let req = String::from_utf8(bytes).unwrap();
            assert!(req.starts_with("POST /test?q=private ") && req.contains("x-test: local"));
            assert!(req.contains("user-agent: NetworkToolkit/"));
            stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /private\r\nSet-Cookie: hidden\r\nContent-Length: 2\r\n\r\nok").await.unwrap()
        });
        let text = run(
            "http",
            Input {
                url,
                method: "POST".into(),
                headers: "X-Test: local".into(),
                body: "hello".into(),
            },
            WAIT,
        )
        .await
        .unwrap();
        task.await.unwrap();
        assert!(
            text.contains("302")
                && text.ends_with("ok")
                && !text.contains("private")
                && !text.contains("hidden")
        );
    }
    #[tokio::test]
    async fn websocket_echo() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/", server.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (stream, _) = server.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            let msg = ws.next().await.unwrap().unwrap();
            ws.send(msg).await.unwrap();
        });
        let text = run(
            "ws",
            Input {
                url,
                body: "hello".into(),
                ..Default::default()
            },
            WAIT,
        )
        .await
        .unwrap();
        task.await.unwrap();
        assert!(text.ends_with("hello"))
    }
    #[tokio::test]
    async fn limits_and_validation() {
        for bad in [
            "file:///secret",
            "http://user:pass@localhost",
            "https://example.org/#fragment",
        ] {
            assert!(endpoint(bad, false).is_err())
        }
        assert!(fields("Host: wrong").is_err());
        assert!(fields("A: ok\rB: bad").is_err());
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/", server.local_addr().unwrap());
        let err = run(
            "ws",
            Input {
                url,
                ..Default::default()
            },
            Duration::from_millis(50),
        )
        .await
        .unwrap_err();
        assert!(err.contains("Timeout"));
        let err = run(
            "json",
            Input {
                body: "private".into(),
                ..Default::default()
            },
            WAIT,
        )
        .await
        .unwrap_err();
        assert!(!err.contains("private"));
        let text = run(
            "compact",
            Input {
                body: "[ 123456789012345678901 ]".into(),
                ..Default::default()
            },
            WAIT,
        )
        .await
        .unwrap();
        assert_eq!(text, "[123456789012345678901]");
    }
    #[test]
    fn pretty_output_limit() {
        let raw = format!(
            "{}{}0{}",
            "[".repeat(100),
            "1,".repeat(22000),
            "]".repeat(100)
        );
        assert!(format_json(&raw, true).is_err());
        assert!(format_json(&raw, false).is_ok());
    }
    #[test]
    fn ip_roundtrip() {
        for s in ["::1", "2001:db8::1", "192.0.2.1", "255.255.255.255"] {
            let out = convert(s).unwrap();
            for line in out.lines().skip(1) {
                let raw = if s.contains(':') {
                    format!("v6:{line}")
                } else {
                    line.into()
                };
                assert_eq!(convert(&raw).unwrap(), out);
            }
        }
        assert!(convert("340282366920938463463374607431768211456").is_err());
    }
}
