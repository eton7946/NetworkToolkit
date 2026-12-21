use super::*;
use http_body_util::Empty;
use hyper::{body::Bytes, client::conn::http1, Request};
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use std::sync::Arc;
use tokio_rustls::{
    rustls::{self, pki_types::ServerName, ClientConfig, RootCertStore},
    TlsConnector,
};

#[derive(Default, Debug, Copy, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    All,
    Tcp,
    Http,
    Tls,
}
#[derive(Default, Debug, Copy, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    #[default]
    Auto,
    Ipv4,
    Ipv6,
}
#[derive(Default, Debug, Copy, Clone, Deserialize)]
pub struct Plan {
    pub mode: Mode,
    pub family: Family,
}

impl std::str::FromStr for Mode {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "all" => Ok(Self::All),
            "tcp" => Ok(Self::Tcp),
            "http" => Ok(Self::Http),
            "tls" => Ok(Self::Tls),
            _ => Err("expected all, tcp, http or tls"),
        }
    }
}
impl std::str::FromStr for Family {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "auto" => Ok(Self::Auto),
            "ipv4" => Ok(Self::Ipv4),
            "ipv6" => Ok(Self::Ipv6),
            _ => Err("expected auto, ipv4 or ipv6"),
        }
    }
}

fn candidates(ips: impl Iterator<Item = IpAddr>, family: Family) -> Result<Vec<IpAddr>, Code> {
    let (mut v4, mut v6) = (Vec::new(), Vec::new());
    for ip in ips {
        let list = if ip.is_ipv4() { &mut v4 } else { &mut v6 };
        if !list.contains(&ip) {
            list.push(ip)
        }
    }
    let mut result = vec![];
    for i in 0..v4.len().max(v6.len()) {
        if family != Family::Ipv6 {
            result.extend(v4.get(i).copied())
        }
        if family != Family::Ipv4 {
            result.extend(v6.get(i).copied())
        }
    }
    if result.is_empty() {
        Err(Code::NoAddress)
    } else {
        Ok(result)
    }
}

async fn connect(
    ips: &[IpAddr],
    port: u16,
    limit: Duration,
) -> Result<(TcpStream, IpAddr, usize), Code> {
    let deadline = tokio::time::Instant::now() + limit;
    let mut last = Code::ConnectFailed;
    for (i, &ip) in ips.iter().enumerate() {
        let budget = deadline.saturating_duration_since(tokio::time::Instant::now())
            / ((ips.len() - i) as u32);
        match timeout(budget, TcpStream::connect((ip, port))).await {
            Ok(Ok(stream)) => return Ok((stream, ip, i + 1)),
            Ok(Err(e)) => last = Code::io(e.kind(), Code::ConnectFailed),
            Err(_) => last = Code::Timeout,
        }
    }
    Err(last)
}

// Keep the portable ring backend explicit even if another dependency enables
// a second rustls provider. It supports conventional TLS 1.2/1.3 groups only.
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}
pub(super) fn system_config() -> Result<Arc<ClientConfig>, Code> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err(Code::TrustStore);
    }
    config(roots)
}
fn config(roots: RootCertStore) -> Result<Arc<ClientConfig>, Code> {
    Ok(Arc::new(
        ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|_| Code::TlsFailed)?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    ))
}
fn tls_error(e: std::io::Error) -> Code {
    use rustls::CertificateError::*;
    match e
        .get_ref()
        .and_then(|err| err.downcast_ref::<rustls::Error>())
    {
        Some(rustls::Error::InvalidCertificate(reason)) => match reason {
            Expired | ExpiredContext { .. } => Code::Expired,
            NotValidYet | NotValidYetContext { .. } => Code::NotYetValid,
            NotValidForName | NotValidForNameContext { .. } => Code::NameMismatch,
            UnknownIssuer => Code::Untrusted,
            _ => Code::InvalidCertificate,
        },
        _ => Code::io(e.kind(), Code::TlsFailed),
    }
}

pub(super) async fn handshake(
    stream: TcpStream,
    host: &str,
    config: Arc<ClientConfig>,
) -> Result<(tokio_rustls::client::TlsStream<TcpStream>, String), Code> {
    let name = ServerName::try_from(host.to_owned()).map_err(|_| Code::NameMismatch)?;
    let tls = TlsConnector::from(config)
        .connect(name, stream)
        .await
        .map_err(tls_error)?;
    let leaf = tls
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|chain| chain.first())
        .ok_or(Code::InvalidCertificate)?;
    let (_, cert) =
        x509_parser::parse_x509_certificate(leaf.as_ref()).map_err(|_| Code::InvalidCertificate)?;
    let expiry = cert.validity().not_after.to_string();
    Ok((tls, expiry))
}

pub(super) const USER_AGENT: &str = concat!("NetworkToolkit/", env!("CARGO_PKG_VERSION"));

async fn head(
    io: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    url: &Url,
) -> Result<u16, Code> {
    use url::Position::*;
    let request = Request::head(&url[BeforePath..AfterQuery])
        .header("host", &url[BeforeHost..AfterPort])
        .header("connection", "close")
        // Some CDNs and APIs reject requests without a client identifier.
        .header("user-agent", USER_AGENT)
        .body(Empty::<Bytes>::new())
        .map_err(|_| Code::RequestFailed)?;
    let (mut tx, conn) = http1::handshake(TokioIo::new(io))
        .await
        .map_err(|_| Code::RequestFailed)?;
    // Drive the connection in this future so cancellation also drops the socket.
    let response = tx.send_request(request);
    tokio::pin!(response);
    let result = tokio::select! {
    r=&mut response=>r,
    _=conn=>response.await,
    };
    result
        .map(|r| r.status().as_u16())
        .map_err(|_| Code::RequestFailed)
}

impl Plan {
    pub async fn run(
        self,
        input: &str,
        port: Option<u16>,
        limit: Duration,
    ) -> Result<Report, String> {
        // The nested HTTP/TLS future is large. Keep it out of both Tauri
        // command futures (diagnose and follow) on the Windows dispatch stack.
        Box::pin(self.execute(input, port, limit, system_config)).await
    }
    async fn execute(
        self,
        input: &str,
        port: Option<u16>,
        limit: Duration,
        trust: impl FnOnce() -> Result<Arc<ClientConfig>, Code> + Send + 'static,
    ) -> Result<Report, String> {
        let (mut url, host) = parse(input)?;
        let port = port.unwrap_or_else(|| url.port_or_known_default().unwrap());
        if port == 0 {
            return Err("連接埠須介於 1–65535".into());
        }
        url.set_port(Some(port)).map_err(|_| "連接埠錯誤")?;
        let web = matches!(self.mode, Mode::Http | Mode::All);
        let secure = self.mode == Mode::Tls || (web && url.scheme() == "https");
        let all = self.mode == Mode::All;
        let start = Instant::now();
        let mut ips = vec![];
        let dns = if let Ok(ip) = host.parse::<IpAddr>() {
            match candidates(std::iter::once(ip), self.family) {
                Ok(list) => {
                    ips = list;
                    Step::new("DNS", Code::LiteralIp, 0)
                }
                Err(e) => Step::new("DNS", e, 0),
            }
        } else {
            stage(limit, "DNS", "檢查主機名稱、IP 版本和 DNS", async {
                let addresses = lookup_host((host.as_str(), port))
                    .await
                    .map_err(|e| Code::io(e.kind(), Code::DnsFailed))?;
                ips = candidates(addresses.map(|a| a.ip()), self.family)?;
                Ok(ips
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "))
            })
            .await
        };
        let mut steps = vec![dns];
        let mut socket = None;
        let mut selected = ips.first().copied();
        let tcp = if ips.is_empty() {
            Step::new("TCP", Code::DnsRequired, 0)
        } else {
            let mut step = stage(limit, "TCP", "檢查服務監聽與防火牆", async {
                let (stream, ip, n) = connect(&ips, port, limit).await?;
                socket = Some(stream);
                selected = Some(ip);
                Ok(format!(
                    "已連線 · IPv{} · 第 {n} 個位址",
                    if ip.is_ipv4() { 4 } else { 6 }
                ))
            })
            .await;
            step.detail += &format!(" · {port}");
            step
        };
        let echo = async {
            if !all {
                return None;
            }
            Some(match selected {
                Some(ip) => ping(ip, limit).await,
                None => Step::new("Ping", Code::DnsRequired, 0),
            })
        };
        let service = async {
            steps.push(tcp);
            let blocked = if ips.is_empty() {
                Code::DnsRequired
            } else {
                Code::Blocked
            };
            let mut tls = None;
            if secure {
                steps.push(if let Some(stream) = socket.take() {
                    stage(
                        limit,
                        "TLS",
                        "檢查系統時間、憑證名稱、信任鏈與服務協定",
                        async {
                            let cfg = tokio::task::spawn_blocking(trust)
                                .await
                                .map_err(|_| Code::TrustStore)??;
                            let (connection, expiry) = handshake(stream, &host, cfg).await?;
                            tls = Some(connection);
                            Ok(format!("驗證通過 · 到期 {expiry}"))
                        },
                    )
                    .await
                } else {
                    Step::new("TLS", blocked, 0)
                })
            }
            if web {
                let name = if secure { "HTTPS" } else { "HTTP" };
                let mut status = None;
                let mut h = if tls.is_none() && socket.is_none() {
                    Step::new(name, blocked, 0)
                } else {
                    stage(limit, name, "檢查 HTTP 服務與網址", async {
                        let n = match tls {
                            Some(stream) => head(stream, &url).await?,
                            None => head(socket.ok_or(Code::Blocked)?, &url).await?,
                        };
                        status = Some(n);
                        Ok(format!("HEAD {n} · {port}"))
                    })
                    .await
                };
                h.http_status = status;
                if let Some(n @ 400..=599) = status {
                    (h.code, h.hint) = if n == 405 {
                        (Code::HeadUnsupported, "服務拒絕 HEAD，未重試 GET")
                    } else {
                        (Code::HttpError, "檢查網址、權限與伺服器狀態")
                    };
                    h.status = h.code.status();
                }
                steps.push(h)
            }
        };
        let (p, ()) = tokio::join!(echo, service);
        if let Some(p) = p {
            steps.insert(1, p)
        }
        let mut text = String::from("Network Toolkit · 匿名診斷\n");
        for s in &steps {
            text += &s.line(true);
            text.push('\n')
        }
        Ok(Report {
            steps,
            text,
            ms: start.elapsed().as_millis(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{date_time_ymd, BasicConstraints, CertificateParams, IsCa, KeyPair};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_rustls::TlsAcceptor;

    #[tokio::test]
    async fn local_ca_sni_expiry_and_http() {
        for (mode, name, year, expected) in [
            (Mode::Tls, "localhost", 2040, Code::Ok),
            (Mode::Http, "localhost", 2040, Code::Ok),
            (Mode::Http, "localhost", 2020, Code::Expired),
            (Mode::Http, "wrong.test", 2040, Code::NameMismatch),
            (Mode::Http, "localhost", 2040, Code::Untrusted),
        ] {
            let ca_key = KeyPair::generate().unwrap();
            let mut params = CertificateParams::default();
            params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            params
                .distinguished_name
                .push(rcgen::DnType::CommonName, "Test root");
            let ca = params.self_signed(&ca_key).unwrap();
            let mut roots = RootCertStore::empty();
            if expected != Code::Untrusted {
                roots.add(ca.der().clone()).unwrap()
            }
            let mut params = CertificateParams::new(vec![name.into()]).unwrap();
            params.not_after = date_time_ymd(year, 1, 1);
            let key = KeyPair::generate().unwrap();
            let leaf = params.signed_by(&key, &ca, &ca_key).unwrap();
            let server = rustls::ServerConfig::builder_with_provider(provider())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(
                    vec![leaf.der().clone()],
                    rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
                )
                .unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let task = tokio::spawn(async move {
                let (socket, _) = listener.accept().await.unwrap();
                let result = TlsAcceptor::from(Arc::new(server)).accept(socket).await;
                if expected != Code::Ok {
                    return;
                }
                let mut stream = result.unwrap();
                assert_eq!(stream.get_ref().1.server_name(), Some("localhost"));
                let mut buf = [0; 1024];
                if mode == Mode::Http {
                    let n = stream.read(&mut buf).await.unwrap();
                    let request = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                    assert!(request.starts_with("head /secret?q=value http/1.1"));
                    assert!(request.contains(&format!("host: localhost:{port}\r\n")));
                    assert!(request.contains("user-agent: networktoolkit/"));
                    stream
                        .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
                        .await
                        .unwrap();
                } else {
                    assert_eq!(stream.read(&mut buf).await.unwrap_or_default(), 0)
                }
            });
            let report = Plan {
                mode,
                family: Family::Ipv4,
            }
            .execute(
                "https://localhost:1/secret?q=value#hidden",
                Some(port),
                Duration::from_secs(5),
                move || config(roots),
            )
            .await
            .unwrap();
            assert_eq!(report.steps[2].code, expected, "{report:?}");
            if expected == Code::Ok {
                assert!(report.text.contains("2040"))
            }
            if mode == Mode::Tls {
                assert_eq!(report.steps.len(), 3)
            } else if expected == Code::Ok {
                assert_eq!(report.steps[3].http_status, Some(204))
            } else {
                assert_eq!(report.steps[3].status, Status::Skipped)
            }
            for sensitive in [
                "localhost",
                "127.0.0.1",
                "secret",
                "value",
                "wrong.test",
                "Test root",
            ] {
                assert!(!report.text.contains(sensitive))
            }
            task.await.unwrap();
        }
    }
    #[tokio::test]
    async fn dual_stack_fallback_and_filter() {
        let v4 = IpAddr::from([127, 0, 0, 1]);
        let v6 = IpAddr::from(std::net::Ipv6Addr::LOCALHOST);
        let ips = [v6, v4, v6];
        assert_eq!(candidates(ips.into_iter(), Family::Auto).unwrap(), [v4, v6]);
        assert_eq!(candidates(ips.into_iter(), Family::Ipv6).unwrap(), [v6]);
        assert_eq!(
            candidates([v4].into_iter(), Family::Ipv6),
            Err(Code::NoAddress)
        );
        let listener = TcpListener::bind((v4, 0)).await.unwrap();
        let (_, ip, n) = connect(
            &[v6, v4],
            listener.local_addr().unwrap().port(),
            Duration::from_secs(4),
        )
        .await
        .unwrap();
        assert_eq!((ip, n), (v4, 2));
    }
    #[tokio::test]
    async fn tcp_only_sends_no_bytes() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let report = Plan {
            mode: Mode::Tcp,
            family: Family::Auto,
        }
        .run("http://127.0.0.1:1", Some(port), Duration::from_secs(2))
        .await
        .unwrap();
        assert_eq!(report.steps.len(), 2);
        assert_eq!(report.steps[1].code, Code::Ok);
        let (mut stream, _) = listener.accept().await.unwrap();
        assert_eq!(stream.read(&mut [0; 1]).await.unwrap(), 0);
    }
}
