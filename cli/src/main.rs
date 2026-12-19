use clap::Parser;
use ntk_core::{cancellable, local, sample, Family, Mode, Plan, Status, Window};
use std::time::Duration;
#[derive(Parser)]
#[command(version, about = "單一主機診斷 · Ctrl+C 取消")]
struct Args {
    #[arg(required_unless_present = "local", conflicts_with = "local")]
    target: Option<String>,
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
    let Some(host) = a.target else {
        println!("{}", local(a.port).await?);
        return Ok(true);
    };
    let limit = Duration::from_secs(a.timeout);
    if a.watch {
        let mut window = Window::default();
        loop {
            let step = sample(&host, limit).await?;
            let line = step.line(false);
            window.record(step);
            let average = window
                .average_ms
                .map(|n| format!("{n} ms"))
                .unwrap_or_else(|| "—".into());
            println!(
                "{line} · 最近成功 {}/{} · 平均程序耗時 {average}",
                window.passed,
                window.samples.len()
            );
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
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
