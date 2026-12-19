use std::{net::TcpListener, process::Command};

#[test]
fn completed_report_exits_zero_unless_strict() {
    // Keep a loopback socket open without responding to HEAD.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/hidden?token=secret",
        listener.local_addr().unwrap()
    );
    for strict in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ntk"));
        cmd.args([&url, "--timeout", "1", "--redact"]);
        if strict {
            cmd.arg("--strict");
        }
        let result = cmd.output().unwrap();
        let report = String::from_utf8(result.stdout).unwrap();
        assert_eq!(result.status.code(), Some(i32::from(strict)), "{report}");
        assert!(report.contains("HTTP Failed [Timeout]"), "{report}");
        for value in ["127.0.0.1", "hidden", "token", "secret"] {
            assert!(!report.contains(value));
        }
    }
}
