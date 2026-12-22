# Network Toolkit 操作手冊

適用版本：1.0.0-rc.1（預發佈版，安裝檔未簽章）

Network Toolkit 用來檢查一台主機或一個服務能不能連、卡在哪一段。它有桌面版，也有命令列工具 `ntk`，兩者共用同一套診斷核心。請只檢查你有權測試的服務。

**目錄**

1. [安裝](#1-安裝)
2. [我該用哪個功能](#2-我該用哪個功能)
3. [一鍵診斷](#3-一鍵診斷)
4. [服務檢查](#4-服務檢查)
5. [持續 Ping](#5-持續-ping)
6. [服務監控](#6-服務監控)
7. [DNS 與路徑](#7-dns-與路徑)
8. [本機資訊](#8-本機資訊)
9. [CIDR 計算](#9-cidr-計算)
10. [開發工具](#10-開發工具)
11. [命令列 ntk](#11-命令列-ntk)
12. [錯誤代碼與處理方式](#12-錯誤代碼與處理方式)
13. [常見問題](#13-常見問題)
14. [資料、隱私與解除安裝](#14-資料隱私與解除安裝)

---

## 1. 安裝

從 [Releases](https://github.com/eton7946/NetworkToolkit/releases) 下載符合系統的檔案。

| 系統 | 桌面版 | 命令列 |
| --- | --- | --- |
| Windows x64 | `Network-Toolkit-版本-windows-x64-setup.exe` | `ntk-版本-windows-x64.exe` |
| macOS（Apple Silicon） | `Network-Toolkit-版本-macos-arm64.app.zip` | `ntk-版本-macos-arm64.tar.gz` |
| Linux x64（Ubuntu 24.04 或更新） | `Network-Toolkit-版本-linux-amd64.deb` | `ntk-版本-linux-x64.tar.gz` |

### 核對檔案

安裝檔沒有簽章，請先算出雜湊，再和同一頁的 `SHA256SUMS` 比對。不一致就不要執行。

```powershell
# Windows PowerShell
Get-FileHash .\Network-Toolkit-*-setup.exe
```

```sh
# macOS
shasum -a 256 Network-Toolkit-*.app.zip
# Linux
sha256sum Network-Toolkit-*.deb
```

### Windows

1. 執行 `setup.exe`。
2. 出現「Windows 已保護您的電腦」時，確認雜湊相符，再選「其他資訊」→「仍要執行」。
3. 依畫面完成安裝，從開始功能表開啟 **Network Toolkit**。

### macOS

1. 解壓縮，把 `Network Toolkit.app` 移到「應用程式」。
2. App 未經 Apple 公證，系統會阻擋。確認雜湊相符後執行：

   ```sh
   xattr -dr com.apple.quarantine "/Applications/Network Toolkit.app"
   ```

### Linux

```sh
sudo apt install ./Network-Toolkit-*-linux-amd64.deb
```

從 rc 版改裝正式版之前，請先移除 rc 版（`sudo apt remove network-toolkit`），否則 apt 會視為降級。

## 2. 我該用哪個功能

| 想知道的事 | 使用 |
| --- | --- |
| 網站打不開，問題在哪一段 | [一鍵診斷](#3-一鍵診斷) |
| 某個埠有沒有開、憑證是否有效 | [服務檢查](#4-服務檢查) |
| 連線是否時好時壞、延遲多少 | [持續 Ping](#5-持續-ping) |
| 服務中斷時想收到通知 | [服務監控](#6-服務監控) |
| DNS 記錄是否正確、封包經過哪些節點 | [DNS 與路徑](#7-dns-與路徑) |
| 本機 IP、閘道，或誰佔用了某個埠 | [本機資訊](#8-本機資訊) |
| 計算網段範圍 | [CIDR 計算](#9-cidr-計算) |
| 測試 API、WebSocket，整理 JSON | [開發工具](#10-開發工具) |

**共通操作**

- 左側切換功能，右上角切換繁體中文或英文。
- 執行中按「停止」可取消。除了服務監控，執行期間不能切換分頁。
- 切換分頁或修改輸入時，畫面上的結果會清除。

## 3. 一鍵診斷

依序檢查 DNS、Ping、TCP、TLS、HTTP(S)，指出哪一段出問題。

1. 輸入主機或網址，例如 `https://example.com`。只輸入主機名稱時視為 HTTPS。
2. 需要時填連接埠。填了之後，TCP、TLS 和 HTTP 都改用這個埠。
3. 按「開始診斷」。

![一鍵診斷結果，五個階段全部通過](images/diagnose.png)

| 階段 | 檢查內容 |
| --- | --- |
| DNS | 主機名稱能否解析成 IP。直接輸入 IP 時略過 |
| Ping | 主機是否回應 ICMP |
| TCP | 能否連上指定的埠 |
| TLS | 憑證是否有效，並顯示到期日。`http://` 網址沒有這一段 |
| HTTP(S) | 以 HEAD 請求取得狀態碼，不跟隨重新導向 |

**怎麼看結果**：從上往下找第一個失敗的階段，問題通常就在那裡。後面顯示「—」的階段是因為前面失敗而略過。只有 Ping 失敗、其他都通過時，多半是對方封鎖了 ICMP，服務本身正常。

**分享結果**：按「複製報告」會複製不含網址、主機名稱和 IP 的文字，適合貼給別人。報告仍保留埠、狀態和耗時。

## 4. 服務檢查

只檢查單一服務，不做 Ping。

| 服務 | 行為 | 適合 |
| --- | --- | --- |
| TCP | 只建立連線，不傳資料 | 資料庫、SSH、RDP 等任何 TCP 埠 |
| TLS | 驗證憑證後就結束 | 查憑證到期日、名稱是否相符 |
| HTTP(S) | 送出 HEAD，讀取狀態碼 | 網站與 API |

「IP 版本」可限定 IPv4 或 IPv6。選「自動」時兩者交錯嘗試，由 IPv4 開始。

![服務檢查結果，TCP 連線遭拒](images/service-refused.png)

上圖的 `Refused` 表示主機有回應，但那個埠沒有服務在監聽。

## 5. 持續 Ping

每次檢查完成後隔一秒再試，畫面保留最近 60 筆。輸入主機後按「開始監測」，看夠了按「停止」。

![持續 Ping 的統計與長條圖](images/ping.png)

- **長條顏色**：綠色是正常回應，灰色是改用系統 ping 成功，橘色是失敗。最新的在右側。
- **P50 / P95**：50% / 95% 的回應不超過這個時間。P95 遠高於 P50，代表偶爾會變慢。
- **抖動**：相鄰兩次延遲的平均差距。數值高時，語音和視訊容易斷續。
- **失敗率**：包含 DNS 解析失敗。

滑鼠移到長條上，或展開「逐筆結果」，可看每一筆的內容。改用系統 ping 時的耗時包含程式啟動時間，所以不列入 RTT 統計。

## 6. 服務監控

定期檢查一個服務，保存歷史，並在中斷或恢復時通知。

### 開始監控

1. 輸入服務根網址或主機，選擇服務類型和間隔（5 到 3600 秒），按「儲存收藏」。
2. 從「已收藏服務」選擇要監控的項目。
3. 要收到通知，**先勾選**「狀態通知」。監控開始後不能更改。
4. 按「開始監控」。

![服務監控畫面，顯示可用率和歷史紀錄](images/monitor.png)

- 收藏只接受網站根目錄，例如 `https://example.com`，不能含路徑、查詢字串或帳號密碼。
- 同一服務用相同類型再存一次，會更新間隔，不會重複新增。
- 桌面版一次監控一個服務。

### 監控中

- 可以切換到其他分頁使用別的功能，監控不會中斷。
- **按視窗的關閉鈕會縮到系統匣，監控繼續執行。** 第一次會跳出提示。沒有在監控時，關閉鈕會直接結束程式。
- 從系統匣（macOS 為畫面上方的選單列）圖示的選單可以開啟、隱藏視窗或結束程式。選「結束」後監控就停止，下次開啟也不會自動繼續。
- 通知只在狀態**改變**時發出。一開始就失敗、之後持續失敗的服務不會通知。

### 看歷史

- **可用率**是最近 1,000 筆中沒有失敗的比例，更舊的紀錄會自動刪除。
- CSV、JSON、HTML 按鈕會匯出歷史，畫面會顯示存檔位置。匯出檔不含服務位址，時間是 Unix 秒。
- 「刪除收藏」會一併刪除該服務的歷史，無法復原。需先停止監控。

頁面下方的「介面流量」是系統累積的收送位元組，每 3 秒更新，不是即時網速。

## 7. DNS 與路徑

**查 DNS 記錄**

1. 輸入網域，選擇記錄類型：A、AAAA、MX、TXT、NS、CNAME、SOA、SRV 或 PTR。
2. 「DNS 伺服器」留空時使用系統設定。填兩個 IP 並以逗號分隔，可比較兩台的結果，例如 `1.1.1.1,8.8.8.8`。
3. 按「查詢」。

PTR 是由 IP 反查名稱，主機欄請填 IP。查詢以未加密的 DNS 傳送。

**路由追蹤**：查詢類型選「路由追蹤」，最多 20 跳。追蹤較慢，建議把逾時設為 30 秒，逾時會捨棄已取得的部分結果。Linux 需要先安裝 `traceroute`。

「顯示」選「遮蔽」時，畫面會隱藏位址和記錄內容，適合截圖。查詢仍會照常送出。

## 8. 本機資訊

| 查詢項目 | 連接埠 | 結果 |
| --- | --- | --- |
| 介面 / 指定埠監聽 | 留空 | 各介面的 IP、閘道與 DNS |
| 介面 / 指定埠監聽 | 填寫 | 監聽該埠的 TCP 服務 |
| 所有 TCP 連線 | 選填 | 所有連線，可依本機埠篩選 |

這一頁會顯示內部 IP，截圖分享前請留意。

## 9. CIDR 計算

輸入位址和前綴，例如 `192.0.2.10/24` 或 `2001:db8::1/64`，按「計算」即可得到網段、遮罩、廣播位址和可用範圍。計算在本機完成，不會連線。

IPv4 的 `/31` 和 `/32` 會保留全部位址，其餘會扣除網路位址和廣播位址。

## 10. 開發工具

| 工具 | 用法 |
| --- | --- |
| HTTP API | 選方法、填網址，可加標頭（每行一組，如 `Content-Type: application/json`）和本文 |
| WebSocket | 填 `ws://` 或 `wss://` 網址，送出一則文字並讀取第一則回應後關閉。訊息留空則只接收 |
| JSON 排版 / 壓縮 | 貼上 JSON。格式錯誤時會指出行與欄 |
| IP 轉換 | 在 IP、十進位、`0x` 十六進位、`0b` 二進位之間轉換。小整數前加 `v6:` 可指定 IPv6 |
| Hosts、路由表、ARP 快取 | 唯讀顯示本機資料 |

![以 HTTP API 工具送出 GET 並取得 JSON](images/tools-http.png)

- HTTP 不跟隨重新導向，回應本文上限 1 MiB。
- `Host`、`Content-Length`、`Connection` 等連線標頭由程式管理，不能自訂。
- 輸入和結果不會存檔。更換工具時欄位會清空。

> **注意**：POST、PUT、PATCH、DELETE 會真的送到伺服器並可能更改資料，送出前請確認網址。

## 11. 命令列 ntk

適合腳本、伺服器，或沒有圖形介面的環境。輸出為繁體中文。

**準備**：Windows 可把檔案改名為 `ntk.exe`，在所在資料夾以 `.\ntk.exe` 執行。macOS 和 Linux 解壓縮後以 `./ntk` 執行，macOS 若遭阻擋，先執行 `xattr -d com.apple.quarantine ntk`。以下範例寫作 `ntk`。

### 常用指令

```sh
ntk https://example.com                            # 一鍵診斷
ntk example.com --mode tcp --port 22               # 埠是否開放
ntk example.com --mode tls                         # 憑證與到期日
ntk example.com --watch                            # 持續 Ping，Ctrl+C 結束
ntk example.com --dns MX --servers 1.1.1.1,8.8.8.8 # 比較兩台 DNS
ntk example.com --trace --timeout 30               # 路由追蹤
ntk --local                                        # 本機介面
ntk --connections --port 8080                      # 本機 8080 埠的連線
ntk --cidr 192.0.2.10/24                           # 網段計算
ntk --traffic                                      # 介面累積流量
```

成功時的輸出：

```text
DNS Passed [Ok] 0 ms 127.0.0.1
Ping Passed [Ok] RTT 0.082 ms 原生 ICMP 回應
TCP Passed [Ok] 0 ms 已連線 · IPv4 · 第 1 個位址 · 443
TLS Passed [Ok] 信任載入與交握 5 ms 驗證通過 · 到期 Jul 10 16:20:06 2027 +00:00
HTTPS Passed [Ok] 0 ms HEAD 200 · 443
總耗時 6 ms
```

### 選項

| 選項 | 說明 |
| --- | --- |
| `--mode all\|tcp\|tls\|http` | 檢查範圍，預設 `all` |
| `--family auto\|ipv4\|ipv6` | IP 版本，預設 `auto` |
| `-p`, `--port` | 連接埠 |
| `--timeout` | 每階段逾時秒數，1 到 60，預設 5 |
| `--redact` | 輸出不含主機、IP 與網址 |
| `--strict` | 有任何階段失敗時回傳 1 |

有些選項不能同時使用，衝突時會直接顯示錯誤。完整清單請執行 `ntk --help`。

### 開發工具

內容由標準輸入讀取：

```sh
echo '{"url":"https://example.com","method":"GET"}' | ntk --tool http
echo '{"url":"wss://example.com","body":"hello"}' | ntk --tool ws
echo '{"a":[1,2]}' | ntk --tool json
echo '0xc0000201' | ntk --tool ip
ntk --tool routes
```

其他可用值為 `compact`、`hosts` 和 `arp`。

### 用在腳本

| 結束代碼 | 意義 |
| --- | --- |
| 0 | 完成。**未加 `--strict` 時，檢查失敗也是 0** |
| 1 | 執行錯誤，或加了 `--strict` 且有階段失敗 |
| 2 | 參數錯誤 |
| 130 | 以 Ctrl+C 取消 |

```sh
if ! ntk https://example.com --mode http --strict; then
  echo "服務異常"
fi
```

## 12. 錯誤代碼與處理方式

代碼顯示在每個階段的方括號內。

| 代碼 | 意義 | 先檢查 |
| --- | --- | --- |
| `DnsFailed` | 無法解析主機 | 拼字、DNS 設定、VPN |
| `NoAddress` | 沒有所選 IP 版本的位址 | 把 IP 版本改回「自動」 |
| `Refused` | 主機拒絕連線 | 服務是否啟動、埠號是否正確 |
| `Timeout` | 時間內沒有回應 | 防火牆、路由，或拉長逾時 |
| `ConnectFailed` | 連線失敗 | 本機網路、VPN、閘道 |
| `NoReply` | Ping 沒有回應 | 對方可能封鎖 ICMP，看 TCP 是否通過 |
| `Expired` | 憑證已過期 | 更新伺服器憑證 |
| `NotYetValid` | 憑證尚未生效 | 本機系統時間 |
| `NameMismatch` | 憑證名稱與主機不符 | 網址是否正確、憑證是否涵蓋該名稱 |
| `Untrusted` | 簽發者不受信任 | 自簽憑證、缺少中繼憑證，或公司代理伺服器 |
| `InvalidCertificate` | 憑證驗證失敗 | 伺服器的憑證設定 |
| `TlsFailed` | TLS 交握失敗 | 該埠是否真的提供 TLS |
| `TrustStore` | 無法載入系統信任根 | 系統 CA 憑證是否安裝 |
| `RequestFailed` | HTTP 請求失敗 | 該埠是否真的提供 HTTP |
| `HttpError` | 連得到，但狀態碼是其他 4xx 或 5xx | 網址、權限、伺服器記錄 |
| `HeadUnsupported` | 伺服器以 405 拒絕 HEAD | 只是警告，服務可達 |
| `PermissionDenied` | 權限不足 | 系統是否允許 ICMP 或該工具 |
| `ToolMissing` | 找不到系統工具 | Linux 安裝 `iputils-ping`、`iproute2`、`traceroute` |
| `ToolFailed` | 系統工具執行失敗 | 在終端機直接執行該工具，查看錯誤 |
| `Blocked`、`DnsRequired` | 因前一階段失敗而略過 | 先處理前面的失敗 |
| `LiteralIp` | 直接輸入 IP，略過 DNS | 不需處理 |
| `Cancelled` | 已取消 | 不需處理 |

## 13. 常見問題

**瀏覽器打得開，這裡卻顯示失敗？**
程式直接連線，不使用系統代理伺服器。必須經過代理才能上網的環境，結果會和瀏覽器不同。另外，需要登入的網站會回傳 401 或 403，程式把它們列為失敗，但服務其實可達。

**勾了通知卻沒看到橫幅？**
檢查系統的通知設定和專注模式。狀態改變時，監控頁也會顯示訊息。

**關掉視窗後程式還在？**
監控中按關閉鈕會縮到系統匣。要完全結束，請從系統匣選單選「結束」。

**開了兩個視窗？**
重複開啟會啟動多個程式，請從系統匣結束多餘的那個。

**監控在電腦睡眠時會繼續嗎？**
不會。電腦睡眠或關機期間不會檢查，也不會留下紀錄。

## 14. 資料、隱私與解除安裝

收藏與歷史存在本機的 `services.sqlite3`，**沒有加密**，內含服務位址。匯出檔也在同一個資料夾。

| 系統 | 資料夾 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\io.github.eton7946.networktoolkit` |
| macOS | `~/Library/Application Support/io.github.eton7946.networktoolkit` |
| Linux | `~/.local/share/io.github.eton7946.networktoolkit` |

- 一鍵診斷、Ping、DNS 和開發工具的內容不會存檔。
- 請勿在網址中放入密碼或權杖。它們會送到目標主機，命令列指令也可能留在 shell 歷史中。

**解除安裝**

- **Windows**：設定 → 應用程式 → Network Toolkit → 解除安裝。預設保留收藏與歷史。
- **macOS**：先結束程式，再刪除 `Network Toolkit.app`。
- **Linux**：`sudo apt remove network-toolkit`

要連資料一起清除，解除安裝後刪除上表的資料夾。

---

問題回報：[GitHub Issues](https://github.com/eton7946/NetworkToolkit/issues)，請附上版本、作業系統和匿名報告。
