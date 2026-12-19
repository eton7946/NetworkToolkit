pub mod developer;
pub mod paths;
mod platform;
pub use platform::{connections, local, traffic, Traffic};
mod cidr;
mod monitor;
pub use cidr::cidr;
use monitor::ping;
pub use monitor::{monitor, Window};
use url::Url;
mod service;
use serde::Serialize;
pub use service::{Family, Mode, Plan};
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
    NoAddress,
    Blocked,
    Expired,
    NotYetValid,
    NameMismatch,
    Untrusted,
    InvalidCertificate,
    TlsFailed,
    TrustStore,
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
            Self::Blocked | Self::LiteralIp | Self::DnsRequired => Status::Skipped,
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
            Self::NoAddress => "沒有符合所選 IP 版本的位址",
            Self::Blocked => "前置連線失敗，已略過",
            Self::Expired => "憑證已過期",
            Self::NotYetValid => "憑證尚未生效",
            Self::NameMismatch => "憑證名稱不符",
            Self::Untrusted => "憑證簽發者不受信任",
            Self::InvalidCertificate => "憑證驗證失敗",
            Self::TlsFailed => "TLS 交握失敗",
            Self::TrustStore => "無法載入系統信任根",
            Self::DnsFailed => "無法解析主機",
            Self::Refused => "連線遭拒",
            Self::Timeout => "逾時",
            Self::PermissionDenied => "權限不足",
            Self::ToolMissing => "找不到系統工具",
            Self::ToolFailed => "系統工具執行失敗",
            Self::NoReply => "未收到回應",
            Self::ConnectFailed => "連線失敗",
            Self::RequestFailed => "HTTP 請求失敗",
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
    pub rtt_ms: Option<f64>,
    pub fallback: bool,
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
            rtt_ms: None,
            fallback: false,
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
        let timing = self.timing();
        format!(
            "{} {:?} [{:?}] {} {} {}",
            self.name, self.status, self.code, timing, detail, self.hint
        )
    }
    pub fn timing(&self) -> String {
        match self.status {
            Status::Skipped => "—".into(),
            _ if self.name == "TLS" => format!("信任載入與交握 {} ms", self.ms),
            _ if self.fallback => format!("程序耗時 {} ms", self.ms),
            _ if self.name == "Ping" => self.rtt_ms.map_or_else(
                || format!("等待 {} ms", self.ms),
                |r| format!("RTT {r:.3} ms"),
            ),
            _ => format!("{} ms", self.ms),
        }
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
pub async fn sample(input: &str, limit: Duration) -> Result<Step, String> {
    let (_, host) = parse(input)?;
    Ok(sample_with(&host, limit, resolve(&host), ping).await)
}

pub async fn diagnose(input: &str, port: Option<u16>, limit: Duration) -> Result<Report, String> {
    Plan::default().run(input, port, limit).await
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
            let (mut stream, _) = listener.accept().await.unwrap();
            if stream.read(&mut [0; 1024]).await.unwrap() > 0 {
                stream.write_all(response).await.unwrap();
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
        let echo = async |_: IpAddr, _: Duration| Step {
            fallback: true,
            ..Step::new("Ping", Code::Ok, 7)
        };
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

/// Persist origins only. Request paths and queries can contain credentials.
pub fn service_origin(input: &str, port: Option<u16>) -> Result<String, String> {
    let (mut url, _) = parse(input)?;
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("收藏只接受主機或網站根目錄，不可含路徑、查詢或片段".into());
    }
    if let Some(p) = port {
        if p == 0 {
            return Err("連接埠不可為零".into());
        }
        url.set_port(Some(p)).map_err(|_| "連接埠格式錯誤")?;
    }
    Ok(url.origin().ascii_serialization())
}
