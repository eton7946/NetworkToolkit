# Network Toolkit v0.2.0

[English](README.en.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

以 Tokio 核心驅動 ntk 命令列與 Tauri 2、Vue 3 繁中桌面版。每次只診斷一個指定目標，請限於有權測試的服務。

## 開始使用

安裝 Rust stable、Node.js 24 及 [Tauri 2 平台依賴](https://v2.tauri.app/start/prerequisites/)。Windows 使用 MSVC C++ Build Tools 和 WebView2，macOS 使用 Xcode Command Line Tools，Ubuntu 套件見 CI。僅用 CLI 可略過 Node 與桌面依賴，Linux 需 C 編譯器及系統 CA 憑證。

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

桌面版選「一鍵診斷」或「服務檢查」輸入主機或網址，可選填連接埠。按「停止」或在終端按 Ctrl+C 取消。瀏覽器單獨開啟 Vite 只可預覽。複製報告與 CLI 的 `--redact` 排除主機、IP、路徑及查詢字串，保留埠、狀態與計時。畫面與本機查詢可能顯示私人資訊。請勿輸入帳密或權杖，網址會送至目標，指令也可能進入 shell 歷史。

## 判讀

- 預設 `--mode all` 為一鍵診斷。服務檢查提供 `tcp`（只建立 TCP，不傳資料）、`tls`（直接 TLS，驗證後結束）和 `http`（依網址執行 HTTP 或 HTTPS HEAD）。裸主機預設 HTTPS。所有階段使用同一埠，依序採用 `--port`、網址埠、協定預設值（HTTPS 443、HTTP 80）。服務選項不適用於監測與本機查詢。
- `--family auto` 將系統解析結果去重，IPv4 優先並與 IPv6 交錯。TCP 按剩餘位址數平分剩餘期限，連線成功後沿用該連線，不因 TLS 或 HTTP 失敗重試。`ipv4`、`ipv6` 限定單一版本。IP 直接輸入會略過解析，版本不符回報 NoAddress。
- DNS、TCP、TLS（含系統信任根載入、交握及驗證）、HTTP（送出 HEAD 至收到回應標頭）分別限時與計時。一鍵診斷於 TCP 嘗試後對選定位址執行 Ping（連線失敗則用首個位址），與後續檢查並行。總時間為實際經過時間。系統解析或憑證載入可能在取消後才結束。Ping 顯示系統程序耗時，包含啟動時間。ICMP 可能被阻擋。
- rustls 使用系統信任根、原主機名稱與 SNI，IP 依 IP 憑證驗證。成功顯示葉憑證到期日。Expired、NotYetValid、NameMismatch、Untrusted 分別代表過期、尚未生效、名稱不符與簽發者不受信任。HTTP/1.1 直連，不跟隨轉址。405 為警告，不重試 GET，其餘 4xx、5xx 標為失敗。前置階段失敗會略過相依檢查。
- 本機監聽查詢使用 Windows/macOS netstat 或 Linux ss，僅支援 TCP。介面及監聽資料不包含在匿名報告。
- 直接使用 IP 和 DNS 失敗後未執行的步驟標為 Skipped，不列入通過率。失敗可依 Refused、Timeout、PermissionDenied、ToolMissing 或 NoReply 等代碼判讀。系統工具的語系與輸出格式可能影響權限及回應判斷。
- 持續 Ping 和 `--watch` 都在每筆完成後等一秒再試。最近 60 筆已完成樣本含 DNS 暫敗及逾時，取消不計入；平均只計成功的 Ping 程序耗時，取整毫秒，無成功時顯示「—」。
- CLI 完成診斷預設回傳 0，即使個別檢查失敗。單次診斷加 `--strict` 時，任何 Failed 回傳 1，單純警告或略過不影響退出碼。輸入驗證或執行錯誤回傳 1，參數解析錯誤為 2，Ctrl+C 為 130。

## 驗證與建置

```sh
npm ci
npm run build
cargo test --workspace
cargo build -p ntk --release
npm run tauri -- build --no-bundle
```

測試使用 loopback 與測試專用 CA 驗證 TCP、TLS 和 HTTP，無須公網服務。可執行檔在 `target/release`。
