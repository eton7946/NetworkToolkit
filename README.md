# Network Toolkit v0.1.1

[English](README.en.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

以 Tokio 核心驅動 ntk 命令列與 Tauri 2、Vue 3 繁中桌面版。每次只診斷一個指定目標，請限於有權測試的服務。

## 開始使用

安裝 Rust stable、Node.js 24 及 [Tauri 2 平台依賴](https://v2.tauri.app/start/prerequisites/)。Windows 使用 MSVC C++ Build Tools 和 WebView2，macOS 使用 Xcode Command Line Tools，Ubuntu 套件見 CI。僅用 CLI 可略過 Node 與桌面依賴，Linux 仍需 pkg-config 與 libssl-dev。

```sh
cargo run -p ntk -- https://example.com --port 443 --timeout 5 --redact --strict
cargo run -p ntk -- localhost --watch
cargo run -p ntk -- --local
cargo run -p ntk -- --local --port 8080
npm ci
npm run tauri -- dev
```

桌面版選「一鍵診斷」輸入主機或網址，可選填 TCP 埠。按「停止」或在終端按 Ctrl+C 取消。瀏覽器單獨開啟 Vite 只可預覽。複製報告與 CLI 的 `--redact` 排除主機、IP、路徑及查詢字串，保留埠、狀態與計時。畫面與本機查詢可能顯示私人資訊。請勿輸入帳密或權杖，網址會送至目標，指令也可能進入 shell 歷史。

## 判讀

- 裸主機預設 HTTPS。DNS 使用系統解析，優先取一個 IPv4。直接輸入 IP 時無須查詢 DNS。解析失敗會略過其餘檢查。
- Ping、TCP、HTTP 同時開始，各自逾時，合計等待通常最多為設定秒數的兩倍。取消會中止等待，底層系統解析可能稍後才結束。Ping 依賴系統 ping，Linux 需允許 ICMP。圖表為程序總耗時，非精確 RTT。失敗可能只是 ICMP 被擋。
- TCP 自訂埠只套用於 TCP。HTTP HEAD 使用網址埠、直連、不跟隨轉址。HTTPS 由原生 TLS 驗證主機與信任鏈。405 表示服務可達但拒絕 HEAD，標為警告，不自動重試 GET。其餘 4xx、5xx 保留狀態碼並標為失敗。尚未獨立測量 TLS。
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

測試使用 loopback 模擬 HTTP，無須公網服務。可執行檔在 `target/release`。
