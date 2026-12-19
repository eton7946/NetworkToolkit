use super::*;

#[cfg(windows)]
async fn native(ip: IpAddr, limit: Duration) -> Result<Duration, Code> {
    use ping_rs::PingError::*;
    tokio::task::spawn_blocking(move || ping_rs::send_ping(&ip, limit, b"NTK", None))
        .await
        .map_err(|_| Code::ToolFailed)?
        .map(|reply| Duration::from_millis(reply.rtt.into()))
        .map_err(|e| match e {
            TimedOut => Code::Timeout,
            OsError(5 | 10013, _) | IpError(0x80070005) => Code::PermissionDenied,
            IpError(_) => Code::NoReply,
            _ => Code::ToolFailed,
        })
}

#[cfg(unix)]
async fn native(ip: IpAddr, limit: Duration) -> Result<Duration, Code> {
    use std::sync::atomic::{AtomicU16, Ordering};
    use surge_ping::{Client, Config, PingIdentifier, PingSequence, SurgeError, ICMP};
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let cfg = Config::builder()
        .kind(if ip.is_ipv4() { ICMP::V4 } else { ICMP::V6 })
        .build();
    let client = Client::new(&cfg).map_err(|e| Code::io(e.kind(), Code::ToolFailed))?;
    let mut sender = client
        .pinger(ip, PingIdentifier(std::process::id() as u16))
        .await;
    sender
        .timeout(limit)
        .ping(PingSequence(NEXT.fetch_add(1, Ordering::Relaxed)), b"NTK")
        .await
        .map(|(_, rtt)| rtt)
        .map_err(|err| match err {
            SurgeError::Timeout { .. } => Code::Timeout,
            SurgeError::IOError(e) => Code::io(e.kind(), Code::ToolFailed),
            _ => Code::NoReply,
        })
}

pub(super) async fn ping(ip: IpAddr, limit: Duration) -> Step {
    probe(limit, native(ip, limit), platform::echo(ip)).await
}
async fn probe(
    limit: Duration,
    native: impl Future<Output = Result<Duration, Code>>,
    fallback: impl Future<Output = Result<String, Code>>,
) -> Step {
    let start = Instant::now();
    let result = timeout(limit, native).await.unwrap_or(Err(Code::Timeout));
    let elapsed = start.elapsed();
    match result {
        Ok(rtt) => Step {
            rtt_ms: Some(rtt.as_secs_f64() * 1000.),
            detail: "原生 ICMP 回應".into(),
            ..Step::new("Ping", Code::Ok, elapsed.as_millis())
        },
        Err(reason @ (Code::PermissionDenied | Code::ToolFailed)) => {
            let mut step = stage(
                limit.saturating_sub(elapsed),
                "Ping",
                "確認系統 ping 可執行且允許 ICMP",
                fallback,
            )
            .await;
            step.fallback = true;
            step.detail = format!(
                "原生 ICMP {}，改用系統 ping · {}",
                reason.message(),
                step.detail
            );
            step
        }
        Err(code) => Step {
            hint: "檢查 ICMP 是否被封鎖",
            ..Step::new("Ping", code, elapsed.as_millis())
        },
    }
}

#[derive(Default, Serialize, Debug, Clone)]
pub struct Window {
    pub samples: std::collections::VecDeque<Step>,
    pub passed: usize,
    // Only successful system ping invocations contribute to this legacy field.
    pub average_ms: Option<u128>,
    pub failure_pct: f64,
    pub rtt: Option<Rtt>,
}

#[derive(Serialize, Debug, Clone)]
pub struct Rtt {
    pub count: usize,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
    pub p50: f64,
    pub p95: f64,
    pub jitter: Option<f64>,
}

impl Window {
    pub fn chart(&self) -> String {
        const LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let max = self.rtt.as_ref().map_or(0., |r| r.max);
        self.samples
            .iter()
            .map(|s| match (s.status, s.rtt_ms) {
                (Status::Passed, Some(n)) if max > 0. => LEVELS[((n / max) * 7.).round() as usize],
                (Status::Passed, Some(_)) => LEVELS[0],
                (Status::Passed, None) => '·',
                _ => '×',
            })
            .collect()
    }

    pub fn record(&mut self, step: Step) {
        if matches!(step.status, Status::Cancelled | Status::Skipped) {
            return;
        }
        if self.samples.len() == 60 {
            self.samples.pop_front();
        }
        self.samples.push_back(step);
        let success = self.samples.iter().filter(|s| s.status == Status::Passed);
        self.passed = success.clone().count();
        self.failure_pct =
            100. * (self.samples.len() - self.passed) as f64 / self.samples.len() as f64;
        let times = success.clone().filter(|s| s.fallback).map(|s| s.ms);
        self.average_ms = times
            .clone()
            .sum::<u128>()
            .checked_div(times.count() as u128);
        let mut values: Vec<_> = success.filter_map(|s| s.rtt_ms).collect();
        let count = values.len();
        if count == 0 {
            self.rtt = None;
            return;
        }
        let jitter = (count > 1).then(|| {
            values.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (count - 1) as f64
        });
        values.sort_by(f64::total_cmp);
        let percentile = |p: usize| values[(count * p).div_ceil(100) - 1];
        self.rtt = Some(Rtt {
            count,
            min: values[0],
            mean: values.iter().sum::<f64>() / count as f64,
            max: values[count - 1],
            p50: percentile(50),
            p95: percentile(95),
            jitter,
        });
    }
}

pub async fn monitor(
    target: &str,
    limit: Duration,
    mut publish: impl FnMut(&Window) -> Result<(), String>,
) -> Result<(), String> {
    let mut window = Window::default();
    loop {
        window.record(sample(target, limit).await?);
        publish(&window)?;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn process_time_never_becomes_rtt() {
        let limit = Duration::from_secs(1);
        let mut w = Window::default();
        w.record(
            probe(limit, async { Err(Code::PermissionDenied) }, async {
                Ok("ok".into())
            })
            .await,
        );
        assert!(w.rtt.is_none() && w.average_ms.is_some());
        w.record(
            probe(limit, async { Err(Code::Timeout) }, async {
                panic!("unexpected retry")
            })
            .await,
        );
        for n in [1, 9, 3] {
            w.record(
                probe(limit, async { Ok(Duration::from_millis(n)) }, async {
                    panic!()
                })
                .await,
            );
        }
        w.record(Step::new("Ping", Code::Cancelled, 0));
        assert_eq!(w.chart(), "·×▂█▃");
        let r = w.rtt.unwrap();
        assert_eq!((w.passed, w.failure_pct, r.count), (4, 20., 3));
        assert_eq!((r.p50, r.p95, r.jitter), (3., 9., Some(7.)));
    }
    #[tokio::test]
    async fn stop_during_interval() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let run = monitor("127.0.0.1", Duration::from_millis(100), |w| {
            tx.try_send(w.samples.len()).unwrap();
            Ok(())
        });
        assert_eq!(cancellable(rx.recv(), run).await, Err(Code::Cancelled));
    }
}
