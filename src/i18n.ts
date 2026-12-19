import { ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";

const key = "ntk.locale";
export const english = ref(false);
try {
  english.value = localStorage.getItem(key) === "en";
} catch {
  /* Session only */
}
export const t = (zh: string, en: string) => (english.value ? en : zh);
watch(
  english,
  (en) => {
    const lang = en ? "en" : "zh-Hant";
    document.documentElement.lang = lang;
    try {
      localStorage.setItem(key, lang);
    } catch {
      /* Language still works without storage */
    }
    if (isTauri())
      void invoke("tray_language", { english: en }).catch(() => {
        /* Tray may be unavailable */
      });
  },
  { immediate: true },
);

// Only translate app-generated diagnostics. Server bodies, files and user input stay verbatim.
const phrases: Record<string, string> = {
  "直接使用 IP，略過 DNS": "IP literal, DNS skipped",
  "DNS 失敗，已略過": "DNS failed, skipped",
  "沒有符合所選 IP 版本的位址": "No address for this family",
  "前置連線失敗，已略過": "Prerequisite failed, skipped",
  憑證已過期: "Certificate expired",
  憑證尚未生效: "Certificate not yet valid",
  憑證名稱不符: "Certificate name mismatch",
  憑證簽發者不受信任: "Untrusted issuer",
  憑證驗證失敗: "Certificate validation failed",
  "TLS 交握失敗": "TLS handshake failed",
  無法載入系統信任根: "Unable to load system roots",
  無法解析主機: "Host lookup failed",
  連線遭拒: "Connection refused",
  權限不足: "Permission denied",
  找不到系統工具: "System tool missing",
  系統工具執行失敗: "System tool failed",
  未收到回應: "No reply",
  連線失敗: "Connection failed",
  "HTTP 請求失敗": "HTTP request failed",
  "服務可達，拒絕 HEAD": "Reachable, HEAD rejected",
  "服務可達，HTTP 狀態異常": "Reachable, HTTP error",
  已取消: "Cancelled",
  "請輸入單一主機或 HTTP(S) 網址，不可含帳密":
    "Enter one host or URL without credentials",
  "檢查主機名稱、IP 版本和 DNS": "Check hostname, IP family and DNS",
  檢查服務監聽與防火牆: "Check listener and firewall",
  "檢查系統時間、憑證名稱、信任鏈與服務協定":
    "Check clock, name, trust chain and protocol",
  "檢查 HTTP 服務與網址": "Check HTTP service and URL",
  "服務拒絕 HEAD，未重試 GET": "HEAD rejected, GET not retried",
  "檢查網址、權限與伺服器狀態": "Check URL, permissions and server status",
  "檢查 ICMP 是否被封鎖": "Check whether ICMP is blocked",
  "確認系統 ping 可執行且允許 ICMP": "Check ping and ICMP permissions",
  "檢查拼字、VPN 與 DNS 設定": "Check spelling, VPN and DNS",
  已連線: "Connected",
  "驗證通過 · 到期": "Verified · expires",
  匿名診斷: "Anonymous report",
  位址已遮蔽: "Address hidden",
  信任載入與交握: "Trust and handshake",
  程序耗時: "Process time",
  "原生 ICMP 回應": "Native ICMP reply",
  "原生 ICMP": "Native ICMP",
  "，改用系統 ping": ", using system ping",
  收到回應: "Reply received",
  等待: "Wait",
  成功: "Passed",
  逾時: "Timeout",
  "請輸入 IPv4/IPv6 和合法前綴，例如 192.0.2.1/24 或 2001:db8::1/64":
    "Enter a valid IPv4 or IPv6 prefix, e.g. 192.0.2.1/24",
  網段: "Network",
  位址總數: "Addresses",
  遮罩: "Mask",
  廣播: "Broadcast",
  可用範圍: "Usable range",
  可用數量: "Usable addresses",
  位址範圍: "Range",
  "IPv6 無廣播": "IPv6 has no broadcast",
  "PTR 請輸入單一 IP": "Enter one IP for PTR",
  請輸入單一網域: "Enter one domain",
  無效網域: "Invalid domain",
  "DNS 伺服器請輸入 IP 或 IP:埠": "Enter an IP or IP:port for DNS",
  "無效 DNS 伺服器": "Invalid DNS server",
  "找不到 DNS，請指定伺服器": "Specify a DNS server",
  "最多比較兩台 DNS": "Compare up to two servers",
  "DNS 設定讀取失敗": "Unable to read DNS settings",
  路由追蹤逾時: "Trace timed out",
  網址格式錯誤: "Invalid URL",
  "請使用完整網址，不可包含帳密或片段":
    "Enter a complete URL without credentials or fragments",
  每行請填入標頭名稱與值: "Use one name and value per header line",
  標頭名稱無效: "Invalid header name",
  此連線標頭由程式管理: "Reserved connection header",
  標頭值無效: "Invalid header value",
  標頭過多: "Too many headers",
  "無法建立 HTTP 客戶端": "HTTP client unavailable",
  系統信任根載入失敗: "Cannot load system roots",
  "HTTP 請求失敗，請檢查網址、連線或 TLS":
    "Request failed. Check URL, network and TLS",
  讀取回應失敗: "Cannot read response",
  "HTTP 回應超過 1 MiB": "Response exceeds 1 MiB",
  "WebSocket 交握失敗": "WebSocket handshake failed",
  傳送失敗: "Send failed",
  "接收失敗或超過 1 MiB": "Receive failed or message exceeds 1 MiB",
  "無法傳送 Pong": "Cannot send Pong",
  "伺服器已關閉連線，未收到資料": "Connection closed before data arrived",
  "無法建立 TCP 連線": "TCP connection failed",
  "IP 或整數格式錯誤": "Invalid IP or integer",
  "無法開啟 Hosts": "Cannot open Hosts",
  "無法讀取 Hosts": "Cannot read Hosts",
  "Hosts 超過 1 MiB": "Hosts exceeds 1 MiB",
  "JSON 匯出失敗或超過 4 MiB": "JSON failed or exceeds 4 MiB",
  輸入過長: "Input too long",
  工具執行逾時: "Tool timed out",
  無法讀寫本機歷史資料庫: "Cannot access local history",
  "收藏只接受主機或網站根目錄，不可含路徑、查詢或片段":
    "Save a host or service origin without path, query or fragment",
  無法取得應用程式目錄: "App directory unavailable",
  無法建立資料目錄: "Cannot create data directory",
  "請選擇服務並設定 5 至 3600 秒間隔":
    "Select a service and an interval of 5–3600 seconds",
  找不到收藏: "Favorite not found",
  監控通道已關閉: "Monitor channel closed",
  無法寫入匯出檔案: "Cannot write export",
  無法讀取網路介面: "Cannot read interfaces",
  查詢失敗: "Lookup failed",
};
const known = Object.keys(phrases).sort((a, b) => b.length - a.length);
export function diagnosticText(text: string) {
  if (!english.value) return text;
  let result = text
    .replace(/第 (\d+) 個位址/g, "address $1")
    .replace(
      /JSON 格式錯誤，第 (\d+) 行第 (\d+) 欄/,
      "Invalid JSON at line $1, column $2",
    );
  for (const key of known)
    if (result.includes(key)) result = result.replaceAll(key, phrases[key]);
  return result;
}
export function localText(tab: number, raw: string) {
  if (!english.value) return raw;
  if (tab === 4) return diagnosticText(raw);
  if (tab === 5)
    return raw
      .replace(/( · \d+) 筆$/gm, "$1 records")
      .replace(/^(\d+ · )位址已遮蔽$/gm, "$1Address hidden");
  return raw
    .replace(/ · 已啟用$/gm, " · Up")
    .replace(/ · 未啟用$/gm, " · Down")
    .replace(/^閘道 /gm, "Gateway ")
    .replace(/ 未提供$/gm, " Unavailable")
    .replace(
      /^找不到 TCP (\d*) (監聽|連線)紀錄$/,
      "No matching TCP entries $1",
    );
}
