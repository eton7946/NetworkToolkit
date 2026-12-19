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

#[test]
fn cidr_is_offline_and_exclusive() {
    let output = Command::new(env!("CARGO_BIN_EXE_ntk"))
        .args(["--cidr", "::1/128"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("::1 – ::1"));
    for arg in ["--watch", "--local", "--connections", "localhost"] {
        let output = Command::new(env!("CARGO_BIN_EXE_ntk"))
            .args(["--cidr", "::1/128", arg])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn tools_never_fall_through_to_diagnosis() {
    for args in [
        ["--tool", "hosts", "localhost"],
        ["--tool", "ip", "--local"],
        ["--tool", "http", "--watch"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_ntk"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
    }
}
