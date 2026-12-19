use clap::Parser;
use ntk_core::{cancellable, local, monitor, Family, Mode, Plan, Status};
use std::time::Duration;
#[derive(Parser)]
#[command(version, about = "單一主機診斷 · Ctrl+C 取消")]
struct Args {
    #[arg(required_unless_present_any=["local","cidr","connections","traffic","tool"], conflicts_with_all=["local","cidr","connections","traffic","tool"])]
    target: Option<String>,
    /// 開發工具。http/ws 由 stdin 讀取 JSON 請求物件，json/compact/ip 讀取原文
    #[arg(long,value_parser=["http","ws","json","compact","ip","hosts","routes","arp"],conflicts_with_all=["dns","servers","trace","traffic","cidr","connections","local","mode","family","watch","redact","strict","port"])]
    tool: Option<String>,
    /// A, AAAA, MX, NS, TXT, CNAME, SOA, SRV, PTR
    #[arg(long,requires="target",conflicts_with_all=["watch","mode","family","port","trace","strict"])]
    dns: Option<String>,
    /// 指定一至兩個 DNS IP，以逗號分隔
    #[arg(long, requires = "dns")]
    servers: Option<String>,
    /// 單一目標路由追蹤
    #[arg(long,requires="target",conflicts_with_all=["watch","mode","family","port","strict"])]
    trace: bool,
    /// 介面累積接收與傳送位元組
    #[arg(long, conflicts_with_all=["local","cidr","connections","mode","family","port","watch","strict","redact"])]
    traffic: bool,
    /// 離線 CIDR 計算
    #[arg(long,conflicts_with_all=["connections","local","watch","redact","strict","port","mode","family"])]
    cidr: Option<String>,
    /// 本機 TCP 連線與監聽，可依本機埠篩選
    #[arg(long,conflicts_with_all=["watch","redact","strict","mode","family"])]
    connections: bool,
    /// all / tcp / http (HTTP or HTTPS) / tls
    #[arg(long, conflicts_with_all=["watch","local"])]
    mode: Option<Mode>,
    /// auto / ipv4 / ipv6
    #[arg(long, conflicts_with_all=["watch","local"])]
    family: Option<Family>,
    #[arg(short,long,value_parser=clap::value_parser!(u16).range(1..))]
    port: Option<u16>,
    #[arg(long,value_parser=clap::value_parser!(u64).range(1..=60),default_value="5")]
    timeout: u64,
    #[arg(long,conflicts_with_all=["local","port","redact"])]
    watch: bool,
    #[arg(long, conflicts_with = "redact")]
    local: bool,
    #[arg(long)]
    redact: bool,
    /// 完成診斷後若有失敗步驟，回傳 1
    #[arg(long,conflicts_with_all=["watch","local"])]
    strict: bool,
}
async fn run(a: Args) -> Result<bool, String> {
    if let Some(kind) = a.tool {
        use ntk_core::developer::{Input, LIMIT};
        use tokio::io::AsyncReadExt;
        let mut raw = String::new();
        if !matches!(kind.as_str(), "hosts" | "routes" | "arp") {
            tokio::io::stdin()
                .take((LIMIT * 2 + 1) as u64)
                .read_to_string(&mut raw)
                .await
                .map_err(|_| "無法讀取 UTF-8")?;
            if raw.len() > LIMIT * 2 {
                return Err("輸入過長".into());
            }
        }
        let input = if matches!(kind.as_str(), "http" | "ws") {
            serde_json::from_str(&raw).map_err(|_| "請提供含 url 的 JSON 請求物件")?
        } else {
            Input {
                body: raw,
                ..Default::default()
            }
        };
        println!(
            "{}",
            ntk_core::developer::run(&kind, input, Duration::from_secs(a.timeout)).await?
        );
        return Ok(true);
    }
    if a.traffic {
        let rows = ntk_core::traffic().await?;
        if rows.is_empty() {
            return Err("無可用流量計數器".into());
        }
        for i in rows {
            println!("{} · RX {} B · TX {} B", i.name, i.rx, i.tx)
        }
        return Ok(true);
    }
    if let Some(input) = a.cidr {
        println!("{}", ntk_core::cidr(&input)?);
        return Ok(true);
    }
    if a.connections {
        println!("{}", ntk_core::connections(a.port, false).await?);
        return Ok(true);
    }
    let Some(host) = a.target else {
        println!("{}", local(a.port).await?);
        return Ok(true);
    };
    let limit = Duration::from_secs(a.timeout);
    if let Some(kind) = a.dns {
        println!(
            "{}",
            ntk_core::paths::dns(
                &host,
                &kind,
                a.servers.as_deref().unwrap_or_default(),
                limit,
                a.redact
            )
            .await?
        );
        return Ok(true);
    }
    if a.trace {
        println!("{}", ntk_core::paths::trace(&host, limit, a.redact).await?);
        return Ok(true);
    }
    if a.watch {
        monitor(&host, limit, |window| {
            let step = window.samples.back().unwrap();
            let metrics = if let Some(r) = &window.rtt {
                let jitter = r.jitter.map(|n| format!("{n:.3}")).unwrap_or_else(||"—".into());
                format!(
                    "RTT ({} 筆) 最小 {:.3} 平均 {:.3} 最大 {:.3} P50 {:.3} P95 {:.3} 抖動 {jitter} ms",
                    r.count, r.min, r.mean, r.max, r.p50, r.p95
                )
            } else {
                "RTT —".into()
            };
            println!(
                "{} · 最近成功 {}/{} · 失敗 {:.1}% · {metrics} [{}]",
                step.line(false), window.passed, window.samples.len(), window.failure_pct, window.chart()
            );
            Ok(())
        }).await?;
        return Ok(true);
    }
    let r = Plan {
        mode: a.mode.unwrap_or_default(),
        family: a.family.unwrap_or_default(),
    }
    .run(&host, a.port, limit)
    .await?;
    if a.redact {
        print!("{}", r.text)
    } else {
        for s in &r.steps {
            println!("{}", s.line(false));
        }
    }
    println!("總耗時 {} ms", r.ms);
    Ok(!a.strict || !r.steps.iter().any(|s| s.status == Status::Failed))
}
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let args = Args::parse();
    let runtime = tokio::runtime::Runtime::new().expect("Tokio");
    let result = runtime.block_on(cancellable(tokio::signal::ctrl_c(), run(args)));
    // A blocking OS resolver may continue after its caller is cancelled.
    runtime.shutdown_timeout(Duration::from_millis(100));
    match result {
        Err(code) => {
            eprintln!("[{code:?}] {}", code.message());
            ExitCode::from(130)
        }
        Ok(Ok(true)) => ExitCode::SUCCESS,
        Ok(Ok(false)) => ExitCode::FAILURE,
        Ok(Err(e)) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
