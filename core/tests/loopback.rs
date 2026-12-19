use ntk_core::diagnose;
use std::time::Duration;
use tokio::net::TcpListener;

#[tokio::test]
async fn stalled_http_does_not_hide_tcp() {
    // Keep the socket open without answering requests.
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let result = diagnose(&url, None, Duration::from_millis(500))
        .await
        .unwrap();
    assert!(result.steps[2].status == ntk_core::Status::Passed);
    assert_eq!(result.steps[3].detail, "逾時");
}

#[tokio::test]
async fn reject_zero_port_before_io() {
    assert!(diagnose("localhost", Some(0), Duration::from_secs(1))
        .await
        .is_err());
}
