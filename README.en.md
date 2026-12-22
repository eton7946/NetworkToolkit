# Network Toolkit v1.0.0-rc.1

[繁體中文](README.md) · [User manual (Traditional Chinese)](docs/manual.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

A Tokio diagnostic core shared by the ntk CLI and a bilingual Tauri 2 / Vue 3 desktop app. Test one authorized host at a time.

**Pre-release with unsigned packages.** Available installers are listed under [Releases](https://github.com/eton7946/NetworkToolkit/releases) and marked Pre-release. See [release notes and verification](RELEASE.md) before using them. Regular CI does not upload packages. Only the manually started pre-release workflow stages a draft.

Switch between Traditional Chinese and English in the top right corner. This preference stays on the device. Press Tab then Enter on Skip to content to bypass navigation. The Ping page includes a text list of samples alongside the chart. CLI and some low-level messages remain in Traditional Chinese. System output, DNS data and server bodies stay in their original language.

Install stable Rust, Node 24 and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For CLI only, skip Node and the webview. Linux CLI builds need a C compiler and system CA certificates. Install system ping and either ss on Linux or netstat on macOS and Windows.

```sh
cargo run -p ntk -- https://example.com --port 443 --timeout 5 --redact --strict
cargo run -p ntk -- localhost --mode tcp --port 8080 --family ipv4
cargo run -p ntk -- "http://[::1]:8080" --mode http --family ipv6
cargo run -p ntk -- example.com --mode tls --timeout 5
cargo run -p ntk -- localhost --watch
cargo run -p ntk -- --local
cargo run -p ntk -- --local --port 8080
cargo run -p ntk -- --connections --port 8080
cargo run -p ntk -- --cidr 192.0.2.1/31
cargo run -p ntk -- --cidr 2001:db8::1/127
cargo run -p ntk -- example.com --dns A --servers 127.0.0.1,127.0.0.2 --redact
cargo run -p ntk -- 127.0.0.1 --dns PTR
cargo run -p ntk -- 127.0.0.1 --trace --timeout 30 --redact
cargo run -p ntk -- --traffic
echo '{"url":"http://127.0.0.1:8080","method":"GET"}' | cargo run -p ntk -- --tool http
echo '{"url":"ws://127.0.0.1:8080","body":"hello"}' | cargo run -p ntk -- --tool ws
echo '[1,2]' | cargo run -p ntk -- --tool json
echo '0xc0000201' | cargo run -p ntk -- --tool ip
cargo run -p ntk -- --tool hosts
cargo run -p ntk -- --tool routes
cargo run -p ntk -- --tool arp
npm ci
npm run tauri -- dev
```

The developer tools tab and `--tool` support HTTP(S), WebSocket, offline JSON formatting and minification, IP conversion and read-only Hosts, route and IPv4 ARP views. HTTP and WebSocket read a JSON object from stdin. HTTP accepts optional `method` (default GET), `headers` (one per line) and `body` strings. WebSocket sends an optional `body` string and closes after the first data message. Direct requests do not follow redirects. HTTP bodies and WebSocket messages are limited to 1 MiB. JSON input is capped at 1 MiB and output at 4 MiB. These tools do not save history. Inputs reach the selected service and output may contain sensitive data. Keep secrets out of commands.

`json`, `compact` and `ip` read raw stdin. IP accepts decimal, `0x` hex or `0b` binary. Prefix small integers with `v6:` for IPv6. Linux routes and neighbors require iproute2.

The desktop 服務監控 tab saves TCP, TLS or HTTP(S) origins, modes and intervals in an unencrypted services.sqlite3 database under the app local data directory. Credentials, non-root paths, queries and fragments are rejected. Start one favorite manually. Monitoring runs in the background and is not interrupted by switching tabs, diagnostics or developer tools. Each stage has a five-second timeout. The interval after completion is 5–3600 seconds. Availability counts checks without a Failed step among the latest 1,000 completed runs. A 405 warning counts as reachable. Unfinished checks are excluded. Deleting a favorite removes its history.

Opt in to notifications on changes. Use the tray menu to hide, reopen or quit. Monitoring continues while hidden and stops on exit. Closing the window while monitoring hides it to the tray, unless no tray is available. Tray and notification availability depend on the OS and permissions. CSV, JSON and HTML exports in the same directory contain only Unix seconds, success, elapsed milliseconds and HTTP status. Manage exported files separately. Active interfaces show cumulative RX/TX bytes every three seconds. `--traffic` takes a single snapshot. Counters may reset or wrap.

DNS supports A, AAAA, NS, MX, CNAME, SOA, SRV, TXT and reverse PTR with TTL in seconds. The default is the first resolver from an active interface. Specify up to two IPs or socket addresses. Queries use plaintext UDP with TCP retry on truncation. Trace uses tracert or traceroute (traceroute6 for macOS IPv6), with 20 hops and an overall timeout that discards partial output. Redaction hides answers and addresses from display. Resolvers still receive queries.

Use Ctrl+C or 停止 to cancel. Vite alone only previews the UI. One-click diagnosis defaults to `--mode all`. The 服務檢查 tab offers `tcp` (connect only, no payload), `tls` (direct TLS verification only) and `http` (HTTP or HTTPS HEAD according to the URL). Bare hosts default to HTTPS. HEAD requests and the developer HTTP tool send a `NetworkToolkit/<version>` User-Agent, which a custom header can override. All stages share one port, taking `--port` first, then the URL port, then the scheme default (443 or 80). Mode and family options apply only to single diagnoses.

`--family auto` deduplicates system results and alternates IPv4 and IPv6, starting with IPv4. Each TCP attempt gets an equal share of the remaining time across remaining addresses. The first connected socket is reused through TLS and HTTP. Later protocol failures do not trigger retries. Choose `ipv4` or `ipv6` to restrict the family. A conflicting literal returns NoAddress.

DNS, TCP, TLS (system root loading, handshake and verification) and HTTP (HEAD through response headers) have separate timers and deadlines. After TCP, all mode pings the selected address or the first candidate if TCP failed, concurrently with remaining work. Total time measures elapsed wall time. OS resolution and root loading can outlive cancellation. ICMP failure does not prevent service checks. The shared Rust watch loop waits one second after each attempt. The rolling 60-sample failure rate includes DNS failures and timeouts, excluding cancellations. Windows native ICMP reports integer milliseconds (including zero on loopback). Linux and macOS use ICMP sockets. Permission or native tool failures fall back to system ping. Its process time includes startup and never enters RTT statistics. A Windows ICMP call may finish after cancellation.

Native successes provide min, mean, max, nearest-rank P50/P95 and jitter (mean absolute difference between successive valid RTTs). CLI bars scale to the rolling peak. × marks failure and · marks fallback success.

`--local` shows addresses with prefixes, gateways and DNS where available. DNS may be system-wide. With a port it shows TCP listeners. `--connections` includes other TCP states with optional exact local port filtering. Offline `--cidr` reports the network and range. IPv4 excludes network and broadcast except on /31 and /32. IPv6 includes the entire range, including /127 and /128.

Rustls uses system trust roots, the original DNS name for SNI and verification, or IP identity for literals. Success shows leaf expiry. Errors include Expired, NotYetValid, NameMismatch and Untrusted. HTTP/1.1 HEAD bypasses proxies and redirects. A 405 indicates reachability with a HEAD warning and no GET retry. Other 4xx/5xx responses fail. Literal IPs skip DNS. Steps blocked by failed prerequisites are skipped too. Skips are excluded from the pass denominator. Codes include Refused, Timeout, PermissionDenied, ToolMissing and NoReply. Ping reply and permission detection depend on OS output and locale.

Completed reports exit 0 by default. For a single diagnosis, `--strict` exits 1 on any Failed step. Warnings and skips alone have no effect. Validation and execution errors exit 1, argument parsing errors 2 and Ctrl+C 130.

Copy or use --redact for a report without addresses or URLs. Ports, status and timing remain. Local output and the screen can contain private data. Avoid secrets in URLs as requests reach the destination and shell history may persist.

After npm ci, run npm run build, cargo test --workspace (loopback fixtures with a private test CA), cargo build -p ntk --release and npm run tauri -- build --no-bundle. Binaries appear in target/release. Run `python scripts/verify_candidate.py --smoke-only` to check native startup, IPC error handling, HTTP diagnosis, service failure and recovery, stop, restart and CIDR. The loopback test uses an isolated in-memory database and limits each launch to 60 seconds.
