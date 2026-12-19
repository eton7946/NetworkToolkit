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

#[tokio::test]
async fn cancel_pending_head_closes_socket() {
    use ntk_core::{cancellable, Code, Mode, Plan};
    use tokio::io::AsyncReadExt;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (signal, stop) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut prefix = [0; 4];
        stream.read_exact(&mut prefix).await.unwrap();
        assert_eq!(&prefix, b"HEAD");
        signal.send(()).unwrap();
        stream.read_to_end(&mut Vec::new()).await.unwrap();
    });
    let plan = Plan {
        mode: Mode::Http,
        ..Default::default()
    };
    let result = cancellable(stop, plan.run(&url, None, Duration::from_secs(5))).await;
    assert!(matches!(result, Err(Code::Cancelled)));
    tokio::time::timeout(Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
}
