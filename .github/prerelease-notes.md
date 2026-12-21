**預發佈版本 1.0.0-rc.1，安裝檔未經簽章。** 請只從本頁下載，並以 `SHA256SUMS` 核對。

## 下載

| 系統 | 桌面版 | 命令列 `ntk` |
| --- | --- | --- |
| Windows x64 | `Network-Toolkit-1.0.0-rc.1-windows-x64-setup.exe` | `ntk-1.0.0-rc.1-windows-x64.exe` |
| macOS（Apple Silicon） | `Network-Toolkit-1.0.0-rc.1-macos-arm64.app.zip` | `ntk-1.0.0-rc.1-macos-arm64.tar.gz` |
| Linux x64（Ubuntu 24.04 或更新） | `Network-Toolkit-1.0.0-rc.1-linux-amd64.deb` | `ntk-1.0.0-rc.1-linux-x64.tar.gz` |

## 首次開啟

- **Windows**：SmartScreen 可能顯示警告。核對雜湊後，選「其他資訊」→「仍要執行」。
- **macOS**：系統會阻擋未公證的 App。核對雜湊並解壓縮後，執行 `xattr -dr com.apple.quarantine "Network Toolkit.app"`。
- **Linux**：`sudo apt install ./Network-Toolkit-1.0.0-rc.1-linux-amd64.deb`。日後改裝正式版前請先移除本版，否則 apt 會視為降級。

## 主要功能

- 單一目標的 DNS、TCP、TLS、HTTP 與 Ping 診斷，可複製匿名報告
- 持續 Ping、DNS 記錄查詢、路由追蹤、CIDR 計算、本機介面與連線
- 服務監控：收藏、歷史、狀態改變通知，以及 CSV、JSON、HTML 匯出。監控在背景執行，不受切換分頁影響，監控中關閉視窗會縮到系統匣
- 開發工具：HTTP、WebSocket、JSON、IP 轉換、Hosts、路由表、ARP
- 桌面版支援繁體中文與英文

## 已知限制

- 重複開啟程式會啟動多個執行個體
- 監控收藏以未加密的 SQLite 存於本機，內含服務位址
- 通知橫幅與系統匣行為因系統設定而異，尚未在各種實機上確認

---

**Pre-release 1.0.0-rc.1 with unsigned packages.** Download only from this page and check files against `SHA256SUMS`. Windows SmartScreen may warn. On macOS (Apple Silicon only), verify and unzip, then run `xattr -dr com.apple.quarantine "Network Toolkit.app"`. The Linux package targets Ubuntu 24.04 or later. Remove it before installing the final version, because apt treats that as a downgrade.

Single-target DNS, TCP, TLS, HTTP and ping diagnostics, continuous ping, DNS lookup, trace, CIDR, background service monitoring and developer tools, with a Traditional Chinese and English desktop UI.

[更新紀錄 / Changelog](https://github.com/eton7946/NetworkToolkit/blob/main/CHANGELOG.md)
