mod platform;
pub use platform::local;
use reqwest::{redirect::Policy, Client, Url};
use serde::Serialize;
use std::{
    future::Future,
    io::ErrorKind,
    net::IpAddr,
    time::{Duration, Instant},
};
use tokio::{
    net::{lookup_host, TcpStream},
    time::timeout,
};

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    Warning,
    Skipped,
    Cancelled,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Ok,
    LiteralIp,
    DnsFailed,
    DnsRequired,
    Refused,
    Timeout,
    PermissionDenied,
    ToolMissing,
    ToolFailed,
    NoReply,
    ConnectFailed,
    RequestFailed,
    HeadUnsupported,
    HttpError,
    Cancelled,
}
impl Code {
    fn status(self) -> Status {
        match self {
            Self::Ok => Status::Passed,
            Self::LiteralIp | Self::DnsRequired => Status::Skipped,
            Self::HeadUnsupported => Status::Warning,
            Self::Cancelled => Status::Cancelled,
            _ => Status::Failed,
        }
    }
    pub fn message(self) -> &'static str {
        match self {
            Self::Ok => "成功",
            Self::LiteralIp => "直接使用 IP，略過 DNS",
            Self::DnsRequired => "DNS 失敗，已略過",
            Self::DnsFailed => "無法解析主機",
            Self::Refused => "連線遭拒",
            Self::Timeout => "逾時",
            Self::PermissionDenied => "權限不足",
            Self::ToolMissing => "找不到系統工具",
            Self::ToolFailed => "系統工具執行失敗",
            Self::NoReply => "未收到回應",
            Self::ConnectFailed => "連線失敗",
            Self::RequestFailed => "HTTP 或 TLS 請求失敗",
            Self::HeadUnsupported => "服務可達，拒絕 HEAD",
            Self::HttpError => "服務可達，HTTP 狀態異常",
            Self::Cancelled => "已取消",
        }
    }
    fn io(kind: ErrorKind, fallback: Self) -> Self {
        match kind {
            ErrorKind::ConnectionRefused => Self::Refused,
            ErrorKind::TimedOut => Self::Timeout,
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            ErrorKind::NotFound if fallback == Self::ToolFailed => Self::ToolMissing,
            _ => fallback,
        }
    }
}

pub async fn cancellable<T>(stop: impl Future, job: impl Future<Output = T>) -> Result<T, Code> {
    tokio::select! { biased;
        _ = stop => Err(Code::Cancelled),
        result = job => Ok(result),
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct Step {
    pub name: &'static str,
    pub status: Status,
    pub code: Code,
    pub http_status: Option<u16>,
    pub ms: u128,
    pub detail: String,
    pub hint: &'static str,
}
impl Step {
    fn new(name: &'static str, code: Code, ms: u128) -> Self {
        Self {
            name,
            code,
            status: code.status(),
            http_status: None,
            ms,
            detail: code.message().into(),
            hint: "",
        }
    }
    pub fn line(&self, redact: bool) -> String {
        let detail = if redact && self.name == "DNS" && self.code == Code::Ok {
            "位址已遮蔽"
        } else {
            &self.detail
        };
        let timing = match self.status {
            Status::Skipped => "—".into(),
            _ if self.name == "Ping" => format!("程序耗時 {} ms", self.ms),
            _ => format!("{} ms", self.ms),
        };
        format!(
            "{} {:?} [{:?}] {} {} {}",
            self.name, self.status, self.code, timing, detail, self.hint
        )
    }
}
#[derive(Default, Serialize, Debug, Clone)]
pub struct Window {
    pub samples: std::collections::VecDeque<Step>,
    pub passed: usize,
    pub average_ms: Option<u128>,
}
impl Window {
    pub fn record(&mut self, step: Step) {
        if self.samples.len() == 60 {
            self.samples.pop_front();
        }
        self.samples.push_back(step);
        let times = self
            .samples
            .iter()
            .filter(|s| s.status == Status::Passed)
            .map(|s| s.ms);
        self.passed = times.clone().count();
        self.average_ms = times.sum::<u128>().checked_div(self.passed as u128);
    }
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
    job: impl Future<Output = Result<String, Code>>,
) -> Step {
    let start = Instant::now();
    let result = timeout(limit, job).await.unwrap_or(Err(Code::Timeout));
    let mut step = Step::new(
        name,
        result.as_ref().err().copied().unwrap_or(Code::Ok),
        start.elapsed().as_millis(),
    );
    match result {
        Ok(detail) => step.detail = detail,
        Err(_) => step.hint = hint,
    }
    step
}

async fn resolve(host: &str) -> Result<IpAddr, Code> {
    let ips = lookup_host((host, 0))
        .await
        .map_err(|e| Code::io(e.kind(), Code::DnsFailed))?;
    ips.min_by_key(|ip| ip.is_ipv6())
        .map(|a| a.ip())
        .ok_or(Code::DnsFailed)
}

async fn address(
    host: &str,
    limit: Duration,
    resolver: impl Future<Output = Result<IpAddr, Code>>,
) -> (Step, Option<IpAddr>) {
    if let Ok(ip) = host.parse() {
        return (Step::new("DNS", Code::LiteralIp, 0), Some(ip));
    }
    let mut ip = None;
    let dns = stage(limit, "DNS", "檢查拼字、VPN 與 DNS 設定", async {
        let addr = resolver.await?;
        ip = Some(addr);
        Ok(addr.to_string())
    })
    .await;
    (dns, ip)
}

async fn sample_with(
    host: &str,
    limit: Duration,
    resolver: impl Future<Output = Result<IpAddr, Code>>,
    echo: impl AsyncFnOnce(IpAddr, Duration) -> Step,
) -> Step {
    let (dns, ip) = address(host, limit, resolver).await;
    match ip {
        Some(ip) => echo(ip, limit).await,
        None => dns,
    }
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
    Ok(sample_with(&host, limit, resolve(&host), ping).await)
}

fn request_error(error: reqwest::Error) -> Code {
    use std::error::Error;
    if error.is_timeout() {
        return Code::Timeout;
    }
    let mut source = error.source();
    while let Some(e) = source {
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            let code = Code::io(io.kind(), Code::RequestFailed);
            if code != Code::RequestFailed {
                return code;
            }
        }
        source = e.source();
    }
    Code::RequestFailed
}
pub async fn diagnose(input: &str, port: Option<u16>, limit: Duration) -> Result<Report, String> {
    let (url, host) = parse(input)?;
    let web = url.port_or_known_default().unwrap();
    let port = port.unwrap_or(web);
    if port == 0 {
        return Err("連接埠須介於 1–65535".into());
    }
    let start = Instant::now();
    let (dns, address) = address(&host, limit, resolve(&host)).await;
    let protocol = if url.scheme() == "https" {
        "HTTPS"
    } else {
        "HTTP"
    };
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
                    .map_err(|e| Code::io(e.kind(), Code::ConnectFailed))
            },
        );
        let secure = url.scheme() == "https";
        let mut status = None;
        let http = stage(
            limit,
            protocol,
            "檢查網址、服務權限、系統時間及憑證信任鏈",
            async {
                let client = Client::builder()
                    .no_proxy()
                    .redirect(Policy::none())
                    .resolve(&host, (ip, web).into())
                    .build()
                    .map_err(|_| Code::RequestFailed)?;
                let res = client.head(url).send().await.map_err(request_error)?;
                status = Some(res.status().as_u16());
                Ok(format!(
                    "服務可達 · HEAD {} · {web} · {}",
                    res.status().as_u16(),
                    if secure { "憑證通過" } else { "未加密" }
                ))
            },
        );
        let (p, mut t, mut h) = tokio::join!(ping(ip, limit), tcp, http);
        if t.status == Status::Failed {
            t.detail += &format!(" · {port}");
        }
        h.http_status = status;
        if let Some(n @ 400..=599) = status {
            h.code = if n == 405 {
                Code::HeadUnsupported
            } else {
                Code::HttpError
            };
            h.status = h.code.status();
            h.hint = if n == 405 {
                "不支援 HEAD，未重試 GET"
            } else {
                "檢查網址、服務權限與伺服器狀態"
            };
        }
        steps.extend([p, t, h]);
    } else {
        steps.extend(["Ping", "TCP", protocol].map(|name| Step::new(name, Code::DnsRequired, 0)));
    }
    let mut text = String::from("Network Toolkit · 匿名診斷\n");
    for s in &steps {
        text += &s.line(true);
        text.push('\n');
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
    async fn serve(response: &'static [u8]) -> Report {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    if stream.read(&mut [0; 1024]).await.unwrap() > 0 {
                        stream.write_all(response).await.unwrap();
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
        assert_eq!(r.steps[0].code, Code::LiteralIp);
        for sensitive in [
            "127.0.0.1",
            "secret",
            "private",
            "token",
            "internal-message",
        ] {
            assert!(!r.text.contains(sensitive))
        }
        r
    }
    #[tokio::test]
    async fn loopback() {
        let r = serve(b"HTTP/1.1 204 No Content\r\n\r\n").await;
        assert!(
            r.steps[2].status == Status::Passed && r.steps[3].status == Status::Passed,
            "{r:?}"
        );
    }
    #[tokio::test]
    async fn reachable_http_status() {
        let r = serve(b"HTTP/1.1 405 internal-message\r\n\r\n").await;
        assert_eq!(r.steps[3].http_status, Some(405));
        assert_eq!(r.steps[3].status, Status::Warning);
        assert_eq!(r.steps[3].code, Code::HeadUnsupported);
        let r = serve(b"HTTP/1.1 503 internal-message\r\n\r\n").await;
        assert_eq!(r.steps[3].http_status, Some(503));
        assert_eq!(r.steps[3].status, Status::Failed);
    }

    #[test]
    fn redact_resolved_address() {
        let mut dns = Step::new("DNS", Code::Ok, 2);
        dns.detail = "2001:db8::1".into();
        assert!(!dns.line(true).contains("2001:db8::1"));
        assert!(dns.line(false).contains("2001:db8::1"));
    }

    #[test]
    fn classify_io() {
        for (kind, code) in [
            (ErrorKind::PermissionDenied, Code::PermissionDenied),
            (ErrorKind::NotFound, Code::ToolMissing),
            (ErrorKind::ConnectionRefused, Code::Refused),
            (ErrorKind::TimedOut, Code::Timeout),
        ] {
            assert_eq!(Code::io(kind, Code::ToolFailed), code);
        }
    }
    #[tokio::test]
    async fn literal_bypasses_resolver() {
        for host in ["127.0.0.1", "::1"] {
            let (dns, ip) = address(host, Duration::from_secs(1), async {
                panic!("unexpected DNS")
            })
            .await;
            assert_eq!(dns.status, Status::Skipped);
            assert_eq!(ip.unwrap().to_string(), host);
        }
    }
    #[tokio::test]
    async fn watch_recovers() {
        let mut window = Window::default();
        assert_eq!(window.average_ms, None);
        let limit = Duration::from_millis(5);
        let echo = async |_: IpAddr, _: Duration| Step::new("Ping", Code::Ok, 7);
        window.record(sample_with("local.test", limit, async { Err(Code::DnsFailed) }, echo).await);
        window.record(sample_with("local.test", limit, std::future::pending(), echo).await);
        assert_eq!(window.samples[0].code, Code::DnsFailed);
        assert_eq!(window.samples[1].code, Code::Timeout);
        assert_eq!(window.average_ms, None);
        window.record(
            sample_with(
                "local.test",
                limit,
                async { Ok("::1".parse().unwrap()) },
                echo,
            )
            .await,
        );
        assert_eq!(
            (window.passed, window.samples.len(), window.average_ms),
            (1, 3, Some(7))
        );
        for _ in 0..60 {
            window.record(Step::new("Ping", Code::NoReply, 300));
        }
        assert_eq!(
            (window.passed, window.samples.len(), window.average_ms),
            (0, 60, None)
        );
    }

    #[tokio::test]
    async fn cancellation_and_deadline_drop_inflight_job() {
        let lock = tokio::sync::Mutex::new(());
        let job = async || {
            let _guard = lock.lock().await;
            std::future::pending::<Result<String, Code>>().await
        };
        let limit = Duration::from_millis(10);
        assert_eq!(
            cancellable(tokio::time::sleep(limit), job()).await,
            Err(Code::Cancelled)
        );
        assert!(lock.try_lock().is_ok());
        assert_eq!(stage(limit, "Ping", "", job()).await.code, Code::Timeout);
        assert!(lock.try_lock().is_ok());
    }
}
