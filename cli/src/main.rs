use clap::Parser;
use ntk_core::{diagnose, local, sample};
use std::time::Duration;
#[derive(Parser)]
#[command(about = "單一主機診斷 · Ctrl+C 取消")]
struct Args {
    #[arg(required_unless_present = "local", conflicts_with = "local")]
    target: Option<String>,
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
}
async fn run(a: Args) -> Result<(), String> {
    let Some(host) = a.target else {
        println!("{}", local(a.port).await?);
        return Ok(());
    };
    let limit = Duration::from_secs(a.timeout);
    if a.watch {
        let (mut total, mut ok, mut sum) = (0u128, 0u128, 0u128);
        loop {
            let s = sample(&host, limit).await?;
            total += 1;
            if s.ok {
                ok += 1;
                sum += s.ms
            }
            println!(
                "{} {} ms · 成功 {ok}/{total} · 平均 {} ms",
                s.detail,
                s.ms,
                sum / ok.max(1)
            );
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    let r = diagnose(&host, a.port, limit).await?;
    if a.redact {
        print!("{}", r.text)
    } else {
        for s in r.steps {
            println!(
                "{} {} {} ms {} {}",
                if s.ok { "✓" } else { "!" },
                s.name,
                s.ms,
                s.detail,
                s.hint
            )
        }
    }
    println!("總耗時 {} ms", r.ms);
    Ok(())
}
#[tokio::main]
async fn main() -> std::process::ExitCode {
    tokio::select! {
    _=tokio::signal::ctrl_c()=>std::process::ExitCode::from(130),
    r=run(Args::parse())=>match r{Ok(())=>std::process::ExitCode::SUCCESS,Err(e)=>{eprintln!("{e}");std::process::ExitCode::FAILURE}}
    }
}
