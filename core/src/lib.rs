mod platform;
pub use platform::local;
use reqwest::{redirect::Policy, Client, Url};
use serde::Serialize;
use std::{
    net::IpAddr,
    time::{Duration, Instant},
};
use tokio::{
    net::{lookup_host, TcpStream},
    time::timeout,
};

#[derive(Serialize, Debug)]
pub struct Step {
    pub name: &'static str,
    pub ok: bool,
    pub ms: u128,
    pub detail: String,
    pub hint: &'static str,
}
#[derive(Serialize, Debug)]
pub struct Report {
    pub steps: Vec<Step>,
    pub text: String,
    pub ms: u128,
}

fn parse(input: &str) -> Result<(Url, String), String> {
    let s = input.trim();
    let bad = "請輸入單一主機或 HTTP(S) 網址，不可含帳密";
    if s.is_empty() || s.contains(char::is_whitespace) || s.contains('\\') {
        return Err(bad.into());
    }
    let url = if s.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("https://[{s}]")
    } else if s.contains("://") {
        s.into()
    } else {
        format!("https://{s}")
    };
    let u = Url::parse(&url).map_err(|_| bad)?;
    if !matches!(u.scheme(), "http" | "https")
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port() == Some(0)
    {
        return Err(bad.into());
    }
    let host = u.host_str().ok_or(bad)?.trim_matches(['[', ']']).to_owned();
    Ok((u, host))
}

async fn stage(
    limit: Duration,
    name: &'static str,
    hint: &'static str,
    job: impl std::future::Future<Output = Result<String, String>>,
) -> Step {
    let start = Instant::now();
    let result = timeout(limit, job)
        .await
        .unwrap_or_else(|_| Err("逾時".into()));
    Step {
        name,
        ms: start.elapsed().as_millis(),
        ok: result.is_ok(),
        hint: if result.is_ok() { "" } else { hint },
        detail: result.unwrap_or_else(|e| e),
    }
}

async fn resolve(host: &str) -> Result<IpAddr, String> {
    let ips = lookup_host((host, 0)).await.map_err(|_| "無法解析主機")?;
    ips.min_by_key(|ip| ip.is_ipv6())
        .map(|a| a.ip())
        .ok_or("沒有可用位址".into())
}
async fn ping(ip: IpAddr, limit: Duration) -> Step {
    stage(
        limit,
        "Ping",
        "可能封鎖 ICMP，請參考 TCP 結果並確認已安裝 ping",
        platform::echo(ip),
    )
    .await
}
pub async fn sample(input: &str, limit: Duration) -> Result<Step, String> {
    let (_, host) = parse(input)?;
    let ip = timeout(limit, resolve(&host))
        .await
        .map_err(|_| "DNS 逾時")??;
    Ok(ping(ip, limit).await)
}
pub async fn diagnose(input: &str, port: Option<u16>, limit: Duration) -> Result<Report, String> {
    let (url, host) = parse(input)?;
    let web = url.port_or_known_default().unwrap();
    let port = port.unwrap_or(web);
    if port == 0 {
        return Err("連接埠須介於 1–65535".into());
    }
    let start = Instant::now();
    let mut address = None;
    let dns = stage(limit, "DNS", "檢查拼字、VPN 與 DNS 設定", async {
        let ip = resolve(&host).await?;
        address = Some(ip);
        Ok(ip.to_string())
    })
    .await;
    let mut steps = vec![dns];
    if let Some(ip) = address {
        let tcp = stage(
            limit,
            "TCP",
            "確認服務正在監聽及防火牆允許連線",
            async {
                TcpStream::connect((ip, port))
                    .await
                    .map(|_| format!("已連線 · {port}"))
                    .map_err(|_| format!("連線失敗 · {port}"))
            },
        );
        let secure = url.scheme() == "https";
        let http = stage(
            limit,
            if secure { "HTTPS" } else { "HTTP" },
            "檢查網址、服務權限、系統時間及憑證信任鏈",
            async {
                let client = Client::builder()
                    .no_proxy()
                    .redirect(Policy::none())
                    .resolve(&host, (ip, web).into())
                    .build()
                    .map_err(|_| "無法初始化用戶端")?;
                let res = client.head(url).send().await.map_err(|_| {
                    if secure {
                        "連線、TLS 憑證驗證或請求失敗"
                    } else {
                        "HTTP 請求失敗"
                    }
                })?;
                let msg = format!(
                    "HEAD {} · {web}{}",
                    res.status().as_u16(),
                    if secure {
                        " · 憑證通過"
                    } else {
                        " · 未加密"
                    }
                );
                if res.status().is_client_error() || res.status().is_server_error() {
                    Err(msg)
                } else {
                    Ok(msg)
                }
            },
        );
        let (p, t, h) = tokio::join!(ping(ip, limit), tcp, http);
        steps.extend([p, t, h]);
    }
    // Only fixed labels, numbers and predefined messages are safe to share.
    let mut text = String::from("Network Toolkit · 匿名診斷\n");
    for s in &steps {
        let detail = if s.name == "DNS" && s.ok {
            "位址已遮蔽"
        } else {
            &s.detail
        };
        text += &format!(
            "{} {} {} ms {} {}\n",
            s.name,
            if s.ok { "✓" } else { "!" },
            s.ms,
            detail,
            s.hint
        );
    }
    Ok(Report {
        steps,
        text,
        ms: start.elapsed().as_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[test]
    fn validation() {
        for s in ["ftp://test", "https://name:pwd@example.com", "host one", ""] {
            assert!(parse(s).is_err())
        }
        assert_eq!(parse("::1").unwrap().1, "::1");
    }
    #[tokio::test]
    async fn loopback() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    if stream.read(&mut [0; 1024]).await.unwrap() > 0 {
                        stream
                            .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
                            .await
                            .unwrap();
                    }
                });
            }
        });
        let r = diagnose(
            &format!("http://{addr}/secret?token=private"),
            None,
            Duration::from_secs(3),
        )
        .await
        .unwrap();
        assert!(r.steps[2].ok && r.steps[3].ok, "{r:?}");
        for sensitive in ["127.0.0.1", "secret", "private"] {
            assert!(!r.text.contains(sensitive))
        }
    }
    #[tokio::test]
    async fn deadline() {
        let s = stage(
            Duration::from_millis(10),
            "test",
            "hint",
            std::future::pending(),
        )
        .await;
        assert_eq!(s.detail, "逾時");
    }
}
