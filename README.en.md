# Network Toolkit v0.2.0

[繁體中文](README.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

A Tokio diagnostic core shared by the ntk CLI and a Traditional Chinese Tauri 2 / Vue 3 desktop app. Test one authorized host at a time.

Install stable Rust, Node 24 and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For CLI only, skip Node and the webview. Linux CLI builds need a C compiler and system CA certificates. Install system ping and either ss on Linux or netstat on macOS and Windows.

```sh
cargo run -p ntk -- https://example.com --port 443 --timeout 5 --redact --strict
cargo run -p ntk -- localhost --mode tcp --port 8080 --family ipv4
cargo run -p ntk -- "http://[::1]:8080" --mode http --family ipv6
cargo run -p ntk -- example.com --mode tls --timeout 5
cargo run -p ntk -- localhost --watch
cargo run -p ntk -- --local
cargo run -p ntk -- --local --port 8080
npm ci
npm run tauri -- dev
```

Use Ctrl+C or 停止 to cancel. Vite alone only previews the UI. One-click diagnosis defaults to `--mode all`. The 服務檢查 tab offers `tcp` (connect only, no payload), `tls` (direct TLS verification only) and `http` (HTTP or HTTPS HEAD according to the URL). Bare hosts default to HTTPS. All stages share one port, taking `--port` first, then the URL port, then the scheme default (443 or 80). Mode and family options apply only to single diagnoses.

`--family auto` deduplicates system results and alternates IPv4 and IPv6, starting with IPv4. Each TCP attempt gets an equal share of the remaining time across remaining addresses. The first connected socket is reused through TLS and HTTP. Later protocol failures do not trigger retries. Choose `ipv4` or `ipv6` to restrict the family. A conflicting literal returns NoAddress.

DNS, TCP, TLS (system root loading, handshake and verification) and HTTP (HEAD through response headers) have separate timers and deadlines. After TCP, all mode pings the selected address or the first candidate if TCP failed, concurrently with remaining work. Total time measures elapsed wall time. OS resolution and root loading can outlive cancellation. ICMP failure does not prevent service checks. Both watch modes retry one second after completion, including after DNS failure. Success counts use the last 60 completed attempts including DNS failures and timeouts, excluding cancellations. Mean ping process duration uses successful attempts only, truncated to milliseconds. No successes display as —. This includes startup overhead and does not measure wire RTT. Local port lookup shows TCP listeners.

Rustls uses system trust roots, the original DNS name for SNI and verification, or IP identity for literals. Success shows leaf expiry. Errors include Expired, NotYetValid, NameMismatch and Untrusted. HTTP/1.1 HEAD bypasses proxies and redirects. A 405 indicates reachability with a HEAD warning and no GET retry. Other 4xx/5xx responses fail. Literal IPs skip DNS. Steps blocked by failed prerequisites are skipped too. Skips are excluded from the pass denominator. Codes include Refused, Timeout, PermissionDenied, ToolMissing and NoReply. Ping reply and permission detection depend on OS output and locale.

Completed reports exit 0 by default. For a single diagnosis, `--strict` exits 1 on any Failed step. Warnings and skips alone have no effect. Validation and execution errors exit 1, argument parsing errors 2 and Ctrl+C 130.

Copy or use --redact for a report without addresses or URLs. Ports, status and timing remain. Local output and the screen can contain private data. Avoid secrets in URLs as requests reach the destination and shell history may persist.

After npm ci, run npm run build, cargo test --workspace (loopback fixtures with a private test CA), cargo build -p ntk --release and npm run tauri -- build --no-bundle. Binaries appear in target/release.
