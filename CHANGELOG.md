# Changelog

## 0.2.0（未發佈）

- 新增「服務檢查」及 CLI `--mode tcp|http|tls|all`、`--family auto|ipv4|ipv6`。自訂埠現在同時覆寫 TCP、TLS 和 HTTP(S)。
- 同一條連線分階段計時，雙棧位址共用 TCP 期限。純 TCP 不傳送資料。TLS 使用系統信任根並顯示到期日及驗證錯誤。
- 增加本機 CA、錯名、過期、不受信任、SNI、雙棧回退與純 TCP 測試。

## 0.1.1（未發佈）

- 統一 GUI 與 CLI 診斷狀態及錯誤碼。IP 略過 DNS，HTTP 405 顯示服務可達及 HEAD 警告。
- 持續監測在 DNS 暫敗後重試。最近 60 筆共用 Rust 統計，成功樣本才計算平均程序耗時。
- 停止時取消等待並清理子程序，避免舊要求污染下次監測。單次 CLI 新增 `--strict`。
- 增加解析、跨語系 Ping、逾時、取消、HTTP 與匿名報告回歸測試。

## 0.1.0

- 建立 Tokio 診斷核心、ntk CLI、Tauri 與 Vue 桌面版，支援單一主機診斷、持續 Ping、本機資訊及匿名報告。
