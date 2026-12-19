# Network Toolkit v0.1.1

[繁體中文](README.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

A Tokio diagnostic core shared by the ntk CLI and a Traditional Chinese Tauri 2 / Vue 3 desktop app. Test one authorized host at a time.

Install stable Rust, Node 24 and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For CLI only, skip Node and the webview. Linux needs pkg-config and OpenSSL development headers. Install system ping and either ss on Linux or netstat on macOS and Windows.

```sh
cargo run -p ntk -- https://example.com --port 443 --timeout 5 --redact --strict
cargo run -p ntk -- localhost --watch
cargo run -p ntk -- --local
cargo run -p ntk -- --local --port 8080
npm ci
npm run tauri -- dev
```

Use Ctrl+C or 停止 to cancel. Vite alone only previews the UI. Bare hosts default to HTTPS. System resolution picks one address, preferring IPv4. If successful, ping, TCP and HTTP HEAD run concurrently with separate deadlines. OS resolution can outlive cancellation. Ping timing includes process overhead. ICMP failure does not prevent TCP. Both watch modes retry one second after completion, including after DNS failure. Success counts use the last 60 completed attempts including DNS failures and timeouts, excluding cancellations. Mean ping process duration uses successful attempts only, truncated to milliseconds. No successes display as —. This includes startup overhead and does not measure wire RTT. Local port lookup shows TCP listeners.

The TCP override leaves the URL port unchanged. HEAD bypasses proxies and redirects, validates HTTPS with native TLS and preserves HTTP status. A 405 indicates reachability with a HEAD warning and no GET retry. Other 4xx/5xx responses fail. TLS timing remains combined. Literal IPs skip DNS. Steps blocked by DNS failure are skipped too. Skips are excluded from the pass denominator. Codes include Refused, Timeout, PermissionDenied, ToolMissing and NoReply. Ping reply and permission detection depend on OS output and locale.

Completed reports exit 0 by default. For a single diagnosis, `--strict` exits 1 on any Failed step. Warnings and skips alone have no effect. Validation and execution errors exit 1, argument parsing errors 2 and Ctrl+C 130.

Copy or use --redact for a report without addresses or URLs. Ports, status and timing remain. Local output and the screen can contain private data. Avoid secrets in URLs as requests reach the destination and shell history may persist.

After npm ci, run npm run build, cargo test --workspace (loopback fixtures), cargo build -p ntk --release and npm run tauri -- build --no-bundle. Binaries appear in target/release.
