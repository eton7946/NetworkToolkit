# Network Toolkit

[繁體中文](README.md) · [Roadmap](ROADMAP.md)

A Tokio diagnostic core shared by the ntk CLI and a Traditional Chinese Tauri 2 / Vue 3 desktop app. Test one authorized host at a time.

Install stable Rust, Node 24 and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For CLI only, skip Node and the webview. Linux needs pkg-config and OpenSSL development headers. Install system ping and either ss on Linux or netstat on macOS and Windows.

```sh
cargo run -p ntk -- https://example.com --port 443 --timeout 5 --redact
cargo run -p ntk -- localhost --watch
cargo run -p ntk -- --local
cargo run -p ntk -- --local --port 8080
npm ci
npm run tauri -- dev
```

Use Ctrl+C or 停止 to cancel. Vite alone only previews the UI. Bare hosts default to HTTPS. System resolution picks one address, preferring IPv4. If successful, ping, TCP and HTTP HEAD run concurrently with separate deadlines. OS resolution can outlive cancellation. Ping timing includes process overhead. ICMP failure does not prevent TCP. Watch charts retain 60 samples. Local port lookup shows TCP listeners.

The TCP override leaves the URL port unchanged. HEAD bypasses proxies and redirects, validates HTTPS with native TLS and flags 4xx/5xx including unsupported HEAD. Connection and certificate errors share a message. A completed CLI report exits successfully even with failed steps.

Copy or use --redact for a report without addresses or URLs. Ports, status and timing remain. Local output and the screen can contain private data. Avoid secrets in URLs as requests reach the destination and shell history may persist.

After npm ci, run npm run build, cargo test --workspace (loopback fixtures), cargo build -p ntk --release and npm run tauri -- build --no-bundle. Binaries appear in target/release.
