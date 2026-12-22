# Network Toolkit v1.0.0-rc.1

[English](README.en.md) · [操作手冊](docs/manual.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

以 Tokio 核心驅動 ntk 命令列與 Tauri 2、Vue 3 繁中與英文桌面版。每次只診斷一個指定目標，請限於有權測試的服務。

**預發佈版本，套件未簽章。** 可用的安裝檔列於 [Releases](https://github.com/eton7946/NetworkToolkit/releases)，標示為 Pre-release。[發行說明與驗證流程](RELEASE.md) 說明原生套件和簽章狀態。一般 CI 不上傳套件，只有手動執行的預發佈流程會產生草稿。

右上角可切換繁體中文或英文，偏好僅存於本機。鍵盤使用者可按 Tab 到「跳到內容」，以 Enter 略過導覽。持續 Ping 可展開逐筆結果，不必依靠顏色判讀。CLI 及部分底層訊息仍為繁中。系統工具、網域資料及伺服器本文保留原文。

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

「開發工具」支援單次 HTTP(S) API 請求與 WebSocket 文字收發，以及離線 JSON 排版、壓縮、IP 轉換和唯讀 Hosts、路由表、IPv4 ARP 快取。CLI 以 `--tool` 選擇，HTTP 與 WebSocket 從標準輸入讀取 JSON 物件。HTTP 可選填 `method`（預設 GET）、`headers`（每行一個標頭）及 `body` 字串。WebSocket 可選填 `body`；留空只接收，讀取第一則資料訊息後關閉。直連且不跟隨轉址，HTTP 本文及 WebSocket 訊息上限 1 MiB。JSON 輸入上限 1 MiB，輸出上限 4 MiB。請求與結果不寫入歷史，輸入仍會傳送至指定服務，輸出可能含機密，請勿在指令或範例中放入真實權杖。

`json`、`compact` 和 `ip` 從標準輸入讀取原文。IP 支援十進位、`0x` 十六進位及 `0b` 二進位，加 `v6:` 將小整數轉為 IPv6。Linux 查詢路由及鄰居需安裝 iproute2。

桌面版「服務監控」支援 TCP、TLS 或 HTTP(S) 根網址。儲存收藏會把服務位址、模式和間隔寫入應用程式本機資料目錄的 SQLite（services.sqlite3，未加密）。不接受帳密、非根路徑、查詢或片段。每次手動啟動一個服務，監控在背景執行，不會因切換分頁、診斷或開發工具而中斷。每階段限時 5 秒，完成後等待 5–3600 秒再試。可用率是最近 1,000 筆已完成檢查中沒有 Failed 的比例，405 警告計為可達。取消不記錄未完成的檢查。刪除收藏會刪除其歷史。

可選擇在狀態改變時接收系統通知。系統匣選單可隱藏、開啟或結束，隱藏後繼續監控，結束後停止。監控中按視窗關閉鈕會縮到系統匣（無系統匣時照常關閉）。通知顯示與系統匣支援視作業系統和權限而定。CSV、JSON、HTML 匯出至相同資料目錄，只含 Unix 秒、是否通過、總毫秒與 HTTP 狀態碼。匯出檔需另行保管或刪除。介面流量為系統累積接收及傳送位元組，桌面每 3 秒更新，CLI 用 `--traffic` 讀取一次。計數器可能重置或回繞。

「DNS 與路徑」提供 A、AAAA、NS、MX、CNAME、SOA、SRV、TXT 及 PTR 反查。DNS 預設使用已啟用介面的第一個解析器，可指定最多兩個 IP 或 IP:埠。直接使用明文 UDP，截斷時改 TCP，列出 TTL（秒）。路由追蹤使用 tracert 或 traceroute（macOS IPv6 需 traceroute6），最多 20 跳，逾時取消並丟棄部分輸出。遮蔽模式隱藏記錄值和位址，仍會將查詢送到指定解析器。

桌面版選「一鍵診斷」或「服務檢查」輸入主機或網址，可選填連接埠。按「停止」或在終端按 Ctrl+C 取消。瀏覽器單獨開啟 Vite 只可預覽。複製報告與 CLI 的 `--redact` 排除主機、IP、路徑及查詢字串，保留埠、狀態與計時。畫面與本機查詢可能顯示私人資訊。請勿輸入帳密或權杖，網址會送至目標，指令也可能進入 shell 歷史。

## 判讀

- 預設 `--mode all` 為一鍵診斷。服務檢查提供 `tcp`（只建立 TCP，不傳資料）、`tls`（直接 TLS，驗證後結束）和 `http`（依網址執行 HTTP 或 HTTPS HEAD）。裸主機預設 HTTPS。HEAD 請求帶 `NetworkToolkit/版本` User-Agent，開發工具 HTTP 亦同，可自行以標頭覆寫。所有階段使用同一埠，依序採用 `--port`、網址埠、協定預設值（HTTPS 443、HTTP 80）。服務選項不適用於監測與本機查詢。
- `--family auto` 將系統解析結果去重，IPv4 優先並與 IPv6 交錯。TCP 按剩餘位址數平分剩餘期限，連線成功後沿用該連線，不因 TLS 或 HTTP 失敗重試。`ipv4`、`ipv6` 限定單一版本。IP 直接輸入會略過解析，版本不符回報 NoAddress。
- DNS、TCP、TLS（含系統信任根載入、交握及驗證）、HTTP（送出 HEAD 至收到回應標頭）分別限時與計時。一鍵診斷於 TCP 嘗試後對選定位址執行 Ping（連線失敗則用首個位址），與後續檢查並行。總時間為實際經過時間。系統解析或憑證載入可能在取消後才結束。Ping 優先使用原生 ICMP。ICMP 可能被阻擋。
- rustls 使用系統信任根、原主機名稱與 SNI，IP 依 IP 憑證驗證。成功顯示葉憑證到期日。Expired、NotYetValid、NameMismatch、Untrusted 分別代表過期、尚未生效、名稱不符與簽發者不受信任。HTTP/1.1 直連，不跟隨轉址。405 為警告，不重試 GET，其餘 4xx、5xx 標為失敗。前置階段失敗會略過相依檢查。
- 本機監聽查詢使用 Windows/macOS netstat 或 Linux ss，僅支援 TCP。介面及監聽資料不包含在匿名報告。
- 直接使用 IP 和 DNS 失敗後未執行的步驟標為 Skipped，不列入通過率。失敗可依 Refused、Timeout、PermissionDenied、ToolMissing 或 NoReply 等代碼判讀。系統工具的語系與輸出格式可能影響權限及回應判斷。
- 持續 Ping 和 `--watch` 共用 Rust 排程，每筆完成後等一秒。最近 60 筆包含 DNS 暫敗及逾時，取消不計。失敗率含 DNS 失敗。Windows 原生 ICMP 為整毫秒（回環可能為 0）；Linux、macOS 使用 ICMP socket。權限不足或原生工具不可用時改用系統 ping，明示含啟動時間的程序耗時，排除於 RTT 統計。Windows 底層 ICMP 可能在取消後才結束。
- RTT 顯示成功原生樣本的最小、平均、最大、最近秩 P50／P95，以及依時間順序相鄰有效 RTT 差值絕對值的平均（抖動）。CLI 圖表由左至右，柱高依目前最大值縮放，× 代表失敗、· 代表降級成功。
- `--local` 顯示介面位址與前綴、閘道及 DNS。可用欄位依平台而定，DNS 可能為系統共用設定。`--local --port` 限定監聽，`--connections` 包含其他 TCP 狀態，`--port` 精確比對本機埠。
- `--cidr` 離線計算網段與位址範圍。IPv4 /31、/32 保留全部位址，其餘排除網路與廣播位址。IPv6 含 /127、/128 均顯示完整範圍。
- CLI 完成診斷預設回傳 0，即使個別檢查失敗。單次診斷加 `--strict` 時，任何 Failed 回傳 1，單純警告或略過不影響退出碼。輸入驗證或執行錯誤回傳 1，參數解析錯誤為 2，Ctrl+C 為 130。

## 驗證與建置

```sh
npm ci
npm run build
cargo test --workspace --locked
cargo build -p ntk --release
npm run tauri -- build --no-bundle
python scripts/verify_candidate.py --smoke-only
```

測試使用 loopback 與測試專用 CA 驗證 TCP、TLS 和 HTTP，無須公網服務。可執行檔在 `target/release`。驗證腳本會以獨立記憶體資料庫檢查桌面版的錯誤回應、HTTP 診斷、監控中斷與恢復、停止、重啟和 CIDR，每次啟動上限 60 秒。
