<script setup lang="ts">
import { t, english, diagnosticText, localText } from "./i18n";
import DeveloperPanel from "./Developer.vue";
import HistoryPanel from "./History.vue";
import { ref, computed, nextTick } from "vue";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import {
  Activity,
  Radio,
  Network,
  ArrowRight,
  ShieldCheck,
  CheckCircle2,
  AlertCircle,
  Globe,
  Plug,
  Copy,
  Monitor,
  Calculator,
  CodeXml,
} from "lucide-vue-next";
type Step = {
  name: string;
  status: "Passed" | "Failed" | "Warning" | "Skipped" | "Cancelled";
  code: string;
  http_status: number | null;
  ms: number;
  rtt_ms: number | null;
  fallback: boolean;
  detail: string;
  hint: string;
};
type Report = { steps: Step[]; text: string; ms: number };
const tabs = computed(() => [
  t("一鍵診斷", "Diagnose"),
  t("持續 Ping", "Ping"),
  t("本機資訊", "Local"),
  t("服務檢查", "Check service"),
  "CIDR",
  t("DNS 與路徑", "DNS & trace"),
  t("服務監控", "Monitor"),
  t("開發工具", "Tools"),
]);
const kind = ref("A"),
  servers = ref(""),
  redact = ref(false);
const mode = ref("tcp"),
  family = ref("auto");
const diagnostic = computed(() => tab.value === 0 || tab.value === 3);
const icons: Record<string, typeof Globe> = {
  DNS: Globe,
  Ping: Radio,
  TCP: Plug,
  TLS: ShieldCheck,
  HTTP: Globe,
  HTTPS: Globe,
};
const tab = ref(0),
  target = ref(""),
  port = ref<string | number>(""),
  seconds = ref(5),
  busy = ref(false),
  message = ref(""),
  info = ref("");
const input = ref(""),
  connections = ref(false);
const report = ref<Report>();
type Stats = {
  samples: Step[];
  passed: number;
  failure_pct: number;
  rtt: null | {
    count: number;
    min: number;
    mean: number;
    max: number;
    p50: number;
    p95: number;
    jitter: number | null;
  };
};
const stats = ref<Stats>();
const points = computed(() => stats.value?.samples ?? []);
const last = computed(() => points.value.at(-1));
const rtt = computed(() => stats.value?.rtt);
const ms = (v?: number | null) => (v == null ? "—" : v.toFixed(3) + " ms");
function timing(s: Step) {
  if (s.status === "Skipped") return "—";
  if (s.rtt_ms != null) return "RTT " + ms(s.rtt_ms);
  return (
    (s.fallback
      ? t("程序耗時 ", "Process time ")
      : s.name === "Ping"
        ? t("等待 ", "Wait ")
        : s.name === "TLS"
          ? t("信任載入與交握 ", "Trust and handshake ")
          : "") +
    s.ms +
    " ms"
  );
}
const summary = computed(() => {
  const steps = report.value?.steps.filter((s) => s.status !== "Skipped") ?? [];
  return (
    steps.filter((s) => s.status === "Passed").length +
    " / " +
    steps.length +
    t(" 通過", " passed")
  );
});

const idle = computed<Record<string, string>>(() => ({
  DNS: t("解析主機位址", "Resolve host"),
  Ping: t("檢查 ICMP 回應", "Check ICMP reply"),
  TCP: t("建立連線", "Connect"),
  TLS: t("驗證憑證與到期日", "Verify certificate and expiry"),
  HTTP: t("讀取 HEAD 狀態碼", "Read HEAD status"),
  HTTPS: t("讀取 HEAD 狀態碼", "Read HEAD status"),
}));
const stages = computed(() => {
  if (report.value) return report.value.steps.map((s) => s.name);
  const all = tab.value === 0,
    web = all || mode.value === "http",
    secure = !/^http:\/\//i.test(target.value.trim());
  return [
    "DNS",
    ...(all ? ["Ping"] : []),
    "TCP",
    ...((web ? secure : mode.value === "tls") ? ["TLS"] : []),
    ...(web ? [secure ? "HTTPS" : "HTTP"] : []),
  ];
});
const resultPanel = ref<HTMLElement>();
const cidrInput = ref<HTMLInputElement>();
let stopped = false;
let generation = 0;
let cancellation: Promise<void> | undefined;
function reset() {
  message.value = "";
  report.value = undefined;
  stats.value = undefined;
  info.value = "";
}
function stop() {
  stopped = true;
  cancellation = invoke<void>("cancel").catch(() => {
    message.value = t("取消指令傳送失敗", "Could not send cancellation");
  });
}
async function run() {
  reset();
  if (!isTauri()) {
    message.value = t(
      "請在桌面應用程式中執行診斷",
      "Run diagnostics in the desktop app",
    );
    return;
  }
  stopped = false;
  cancellation = undefined;
  busy.value = true;
  try {
    const current = ++generation;
    if (tab.value === 4) {
      info.value = await invoke<string>("cidr", { input: input.value });
      await nextTick();
      resultPanel.value?.focus();
      return;
    }
    const args = {
      connections: connections.value,
      id: await invoke<number>("begin"),
      target: target.value.trim(),
      port: port.value !== "" ? Number(port.value) : null,
      seconds: seconds.value,
      plan: {
        mode: tab.value === 0 ? "all" : mode.value,
        family: family.value,
      },
    };
    if (stopped) return;
    if (tab.value === 5)
      info.value = await invoke<string>("path_check", {
        ...args,
        kind: kind.value,
        servers: servers.value,
        redact: redact.value,
      });
    else if (diagnostic.value)
      report.value = await invoke<Report>("diagnose", args);
    else if (tab.value === 2) info.value = await invoke<string>("local", args);
    else {
      const updates = new Channel<Stats>();
      updates.onmessage = (data) => {
        if (!stopped && generation === current) stats.value = data;
      };
      await invoke("monitor", { ...args, updates });
    }
  } catch (e) {
    message.value = String(e);
  } finally {
    if (stopped) {
      report.value = undefined;
      info.value = "";
      message.value = t("[Cancelled] 已取消", "[Cancelled] Cancelled");
      await cancellation;
    }
    busy.value = false;
    if (tab.value === 4 && message.value) {
      await nextTick();
      cidrInput.value?.focus();
    }
  }
}
async function copy() {
  try {
    await navigator.clipboard.writeText(diagnosticText(report.value!.text));
    message.value = t("已複製匿名報告", "Anonymous report copied");
  } catch {
    message.value = t(
      "無法存取剪貼簿，請展開報告手動複製",
      "Clipboard unavailable. Expand the report to copy manually.",
    );
  }
}
</script>
<template>
  <a class="skip" href="#task">{{ t("跳到內容", "Skip to content") }}</a>
  <header>
    <strong><Activity /> Network Toolkit</strong>
    <div class="settings">
      <small>v1.0.0-rc.1</small>
      <button
        class="locale"
        :disabled="busy"
        :lang="english ? 'zh-Hant' : 'en'"
        @click="english = !english"
      >
        {{ english ? "繁體中文" : "English" }}
      </button>
    </div>
  </header>
  <main>
    <nav :aria-label="t('工具導覽', 'Tools')">
      <button
        v-for="(name, i) in tabs"
        :key="i"
        :aria-current="i === tab ? 'page' : undefined"
        :disabled="busy"
        :class="{ active: i === tab }"
        @click="
          tab = i;
          reset();
        "
      >
        <component
          :is="
            [
              Network,
              Radio,
              Monitor,
              Plug,
              Calculator,
              Globe,
              Activity,
              CodeXml,
            ][i]
          "
        />{{ name }}
      </button>
    </nav>
    <div class="workspace">
      <h1 id="task" tabindex="-1">
        {{
          [
            t("檢查網路連線", "Network diagnosis"),
            t("追蹤連線品質", "Ping monitor"),
            t("檢視本機網路", "Local network"),
            t("檢查單一服務", "Service check"),
            t("離線 CIDR 計算", "Offline CIDR calculator"),
            t("DNS 記錄與路由追蹤", "DNS records and route tracing"),
            t("服務監控與歷史", "Service monitoring and history"),
            t("開發工具", "Tools"),
          ][tab]
        }}
      </h1>
      <p>
        {{
          [
            t(
              "輸入單一主機或網址，逐項檢查連線。自訂埠套用至所有服務階段。",
              "Enter one host or URL. A custom port applies to every service stage.",
            ),
            t(
              "每次完成後間隔一秒，顯示最近 60 筆。原生 ICMP 無法使用時改用系統 ping，程序耗時不計入 RTT。DNS 暫敗會重試。",
              "The last 60 checks update one second after each attempt. DNS failures are retried. System ping fallback time is excluded from RTT.",
            ),
            t(
              "預設列出介面、閘道與 DNS。填入本機埠可查監聽紀錄，或切換至所有 TCP 連線。",
              "View interfaces, gateways and DNS. Enter a port to find listeners or select all TCP connections.",
            ),
            t(
              "TCP 只建立連線。TLS 驗證憑證後停止。HTTP(S) 依網址傳送 HEAD，裸主機預設 HTTPS。",
              "TCP connects only. TLS verifies the certificate. HTTP(S) sends HEAD using the URL scheme. Bare hosts default to HTTPS.",
            ),
            t(
              "輸入 IPv4 或 IPv6 位址及前綴長度。計算在本機完成，不發送網路請求。",
              "Enter an IPv4 or IPv6 address and prefix. Calculations run locally without network access.",
            ),
            t(
              "查詢單一網域，PTR 請輸入 IP。留空使用系統介面的 DNS，或用逗號分隔兩個解析器 IP。路由追蹤限 20 跳。",
              "Enter a domain or an IP for PTR. Leave DNS blank for system settings or compare two comma-separated resolver IPs. Trace stops at 20 hops.",
            ),
            t(
              "收藏會在本機保存服務位址。手動啟動後定期檢查，切換其他分頁不會中斷，監控中關閉視窗會縮到系統匣。通知只在狀態改變時傳送。",
              "Favorites store addresses locally. Start monitoring manually. It keeps running while you use other tabs, and closing the window hides it to the tray. Alerts only fire on status changes.",
            ),
            t(
              "輸入與結果不寫入歷史。網路請求會送出標頭和本文，畫面可能含敏感資料。",
              "Inputs and results stay out of history. Network requests send your headers and body. Results may contain sensitive data.",
            ),
          ][tab]
        }}
      </p>
      <!-- v-show has no effect on a component with several root nodes. -->
      <div v-show="tab === 6"><HistoryPanel :visible="tab === 6" /></div>
      <DeveloperPanel v-if="tab === 7" @busy="busy = $event" />
      <template v-else-if="tab === 6"></template>
      <form v-else-if="tab === 4" @submit.prevent="run">
        <label
          >{{ t("位址與前綴", "Address and prefix")
          }}<input
            ref="cidrInput"
            v-model="input"
            :aria-invalid="message ? 'true' : undefined"
            :aria-describedby="message ? 'task-message' : undefined"
            required
            :placeholder="
              t(
                '192.0.2.1/24 或 2001:db8::1/64',
                '192.0.2.1/24 or 2001:db8::1/64',
              )
            "
            @input="reset"
            :disabled="busy"
        /></label>
        <button class="go" :disabled="busy">
          {{ t("計算", "Calculate") }} <Calculator />
        </button>
      </form>
      <form v-else @submit.prevent="run">
        <label v-if="tab === 2"
          >{{ t("查詢項目", "View")
          }}<select v-model="connections" @change="reset" :disabled="busy">
            <option :value="false">
              {{ t("介面 / 指定埠監聽", "Interfaces / listeners by port") }}
            </option>
            <option :value="true">
              {{ t("所有 TCP 連線", "All TCP connections") }}
            </option>
          </select></label
        >
        <label v-if="tab !== 2"
          >{{ t("主機或網址", "Host or URL")
          }}<input
            required
            v-model="target"
            :disabled="busy"
            :placeholder="
              t('例如 https://example.com', 'e.g. https://example.com')
            "
            @input="reset"
        /></label>
        <template v-if="tab === 5">
          <label
            >{{ t("查詢", "Lookup")
            }}<select v-model="kind" :disabled="busy" @change="reset">
              <option
                v-for="k in [
                  'A',
                  'AAAA',
                  'MX',
                  'TXT',
                  'NS',
                  'CNAME',
                  'SOA',
                  'SRV',
                  'PTR',
                  'trace',
                ]"
                :value="k"
              >
                {{ k === "trace" ? t("路由追蹤", "Trace") : k }}
              </option>
            </select></label
          >
          <label v-if="kind !== 'trace'" style="width: 190px"
            >{{ t("DNS 伺服器", "DNS servers")
            }}<input
              v-model="servers"
              :placeholder="t('系統設定', 'System settings')"
              :disabled="busy"
              @input="reset"
          /></label>
          <label
            >{{ t("顯示", "Display")
            }}<select v-model="redact" :disabled="busy" @change="reset">
              <option :value="false">{{ t("完整", "Full") }}</option>
              <option :value="true">{{ t("遮蔽", "Redacted") }}</option>
            </select></label
          >
        </template>
        <label v-if="tab !== 1 && tab !== 5"
          >{{ t("連接埠", "Port")
          }}<input
            type="number"
            min="1"
            max="65535"
            v-model="port"
            :disabled="busy"
            :placeholder="tab === 2 ? t('選填', 'Optional') : t('自動', 'Auto')"
            @input="reset"
        /></label>
        <label v-if="tab === 3"
          >{{ t("服務", "Service")
          }}<select v-model="mode" @change="reset" :disabled="busy">
            <option value="tcp">TCP</option>
            <option value="http">HTTP(S)</option>
            <option value="tls">TLS</option>
          </select></label
        >
        <label v-if="diagnostic"
          >{{ t("IP 版本", "IP version")
          }}<select v-model="family" @change="reset" :disabled="busy">
            <option value="auto">{{ t("自動", "Auto") }}</option>
            <option value="ipv4">IPv4</option>
            <option value="ipv6">IPv6</option>
          </select></label
        >
        <label v-if="tab !== 2"
          >{{
            tab === 5
              ? t("查詢逾時", "Timeout")
              : t("每階段逾時", "Stage timeout")
          }}<select v-model="seconds" @change="reset" :disabled="busy">
            <option v-for="n in [2, 5, 10, 30]" :value="n">
              {{ n }} {{ t("秒", "s") }}
            </option>
          </select></label
        >
        <button class="go" v-if="!busy">
          {{
            [
              t("開始診斷", "Diagnose"),
              t("開始監測", "Start ping"),
              t("查詢", "Lookup"),
              t("開始檢查", "Check"),
              "",
              t("查詢", "Lookup"),
            ][tab]
          }}
          <ArrowRight />
        </button>
        <button v-else type="button" class="stop" @click="stop">
          {{ t("停止", "Stop") }}
        </button>
      </form>
      <p id="task-message" role="status" v-if="message">
        {{ diagnosticText(message) }}
      </p>
      <section v-if="diagnostic">
        <div class="top">
          <b>{{ t("診斷結果", "Results") }}</b><small role="status">{{
            busy
              ? t("檢查中…", "Checking…")
              : report
                ? report.ms + " ms · " + summary
                : t("等待開始", "Ready")
          }}</small>
        </div>
        <article v-for="(name, i) in stages">
          <component :is="icons[name]" /><b>{{
            report?.steps[i]?.name || name
          }}</b>
          <template v-if="report?.steps[i]"
            ><div>
              <span class="sr">{{ report.steps[i].status }}</span>{{
                diagnosticText(report.steps[i].detail)
              }}<small
                >[{{ report.steps[i].code }}]
                {{ diagnosticText(report.steps[i].hint) }}</small
              >
            </div>
            <code>{{ timing(report.steps[i]) }}</code>
            <span v-if="report.steps[i].status === 'Skipped'">—</span>
            <CheckCircle2
              v-else-if="report.steps[i].status === 'Passed'"
              class="ok" /><AlertCircle v-else class="warn"
          /></template>
          <template v-else
            ><span>{{ idle[name] }}</span
            ><code>—</code></template
          >
        </article>
        <footer>
          <small>{{
            t(
              "匿名報告已排除網址、主機名稱和 IP",
              "Report excludes URLs, hostnames and IP addresses",
            )
          }}</small><button :disabled="!report" @click="copy">
            <Copy />{{ t("複製報告", "Copy report") }}
          </button>
        </footer>
        <details v-if="report">
          <summary>{{ t("預覽匿名報告", "Preview anonymous report") }}</summary>
          <pre>{{ diagnosticText(report.text) }}</pre>
        </details>
      </section>
      <section v-if="tab === 1">
        <div class="top">
          <b>{{
            english
              ? `Passed ${stats?.passed ?? 0} / ${points.length}`
              : `最近 ${points.length} 次　成功 ${stats?.passed ?? 0} 次`
          }}</b>
          <small
            >{{ t("失敗率", "Failure rate") }}
            {{ stats ? stats.failure_pct.toFixed(1) + "%" : "—" }} · RTT
            {{ rtt?.count ?? 0 }} {{ t("筆", "samples") }}</small
          >
        </div>
        <div class="metrics">
          <div
            v-for="[label, value] in [
              [t('最小', 'Min'), rtt?.min],
              [t('平均', 'Mean'), rtt?.mean],
              [t('最大', 'Max'), rtt?.max],
              ['P50', rtt?.p50],
              ['P95', rtt?.p95],
              [t('抖動', 'Jitter'), rtt?.jitter],
            ] as const"
          >
            <small>{{ label }}</small><b>{{ ms(value) }}</b>
          </div>
        </div>
        <div
          role="img"
          class="chart"
          :aria-label="t('最近 60 筆 ICMP 回應', 'Last 60 ICMP checks')"
        >
          <i
            v-for="(s, index) in points"
            :key="index"
            :class="{
              miss: s.status !== 'Passed',
              fallback: s.fallback && s.status === 'Passed',
            }"
            :style="{
              height:
                s.rtt_ms == null
                  ? '8px'
                  : Math.max(3, (100 * s.rtt_ms) / (rtt?.max || 1)) + '%',
            }"
            :title="diagnosticText(s.detail) + ' · ' + timing(s)"
          ></i>
        </div>
        <p>
          {{
            t(
              "綠色為原生 RTT，灰色為系統 ping 成功，橘色為失敗。最新樣本在右側。",
              "Green bars show native RTT. Gray marks fallback success and orange marks failure. Newest samples appear on the right.",
            )
          }}
        </p>
        <details v-if="points.length">
          <summary>{{ t("逐筆結果", "Sample details") }}</summary>
          <ol>
            <li v-for="(point, i) in points" :key="i">
              {{ point.name }} · {{ point.code }} · {{ timing(point) }}
            </li>
          </ol>
        </details>
        <div role="status" v-if="last">
          {{ last.name }} · {{ diagnosticText(last.detail) }} [{{ last.code }}]
          ·
          {{ timing(last) }}
        </div>
      </section>
      <section v-if="tab === 2 || tab === 4 || tab === 5">
        <pre ref="resultPanel" tabindex="0" role="status">{{
          localText(tab, info) ||
          (tab === 4
            ? t("等待計算", "Ready to calculate")
            : t("等待查詢", "Ready to look up"))
        }}</pre>
      </section>
    </div>
  </main>
</template>
