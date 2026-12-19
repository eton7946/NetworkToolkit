<script setup lang="ts">
import DeveloperPanel from "./Developer.vue";
import HistoryPanel from "./History.vue";
import { ref, computed } from "vue";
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
const tabs = [
  "一鍵診斷",
  "持續 Ping",
  "本機資訊",
  "服務檢查",
  "CIDR",
  "DNS 與路徑",
  "服務監控",
  "開發工具",
];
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
      ? "程序耗時 "
      : s.name === "Ping"
        ? "等待 "
        : s.name === "TLS"
          ? "信任載入與交握 "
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
    " 通過"
  );
});

const idle: Record<string, string> = {
  DNS: "解析主機位址",
  Ping: "檢查 ICMP 回應",
  TCP: "建立連線",
  TLS: "驗證憑證與到期日",
  HTTP: "讀取 HEAD 狀態碼",
  HTTPS: "讀取 HEAD 狀態碼",
};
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
    message.value = "取消指令傳送失敗";
  });
}
async function run() {
  reset();
  if (!isTauri()) {
    message.value = "請在桌面應用程式中執行診斷";
    return;
  }
  stopped = false;
  cancellation = undefined;
  busy.value = true;
  try {
    const current = ++generation;
    if (tab.value === 4) {
      info.value = await invoke<string>("cidr", { input: input.value });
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
      message.value = "[Cancelled] 已取消";
      await cancellation;
    }
    busy.value = false;
  }
}
async function copy() {
  try {
    await navigator.clipboard.writeText(report.value!.text);
    message.value = "已複製匿名報告";
  } catch {
    message.value = "無法存取剪貼簿，請展開報告手動複製";
  }
}
</script>
<template>
  <header>
    <strong><Activity /> Network Toolkit</strong><small>NTK　/　06</small>
  </header>
  <main>
    <nav>
      <button
        v-for="(name, i) in tabs"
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
    <h1>
      {{
        [
          "檢查網路連線",
          "追蹤連線品質",
          "檢視本機網路",
          "檢查單一服務",
          "離線 CIDR 計算",
          "DNS 記錄與路由追蹤",
          "服務監控與歷史",
          "開發工具",
        ][tab]
      }}
    </h1>
    <p>
      {{
        [
          "輸入單一主機或網址，逐項檢查連線。自訂埠套用至所有服務階段。",
          "每次完成後間隔一秒，顯示最近 60 筆。原生 ICMP 無法使用時改用系統 ping，程序耗時不計入 RTT。DNS 暫敗會重試。",
          "預設列出介面、閘道與 DNS。填入本機埠可查監聽紀錄，或切換至所有 TCP 連線。",
          "TCP 只建立連線。TLS 驗證憑證後停止。HTTP(S) 依網址傳送 HEAD，裸主機預設 HTTPS。",
          "輸入 IPv4 或 IPv6 位址及前綴長度。計算在本機完成，不發送網路請求。",
          "查詢單一網域，PTR 請輸入 IP。留空使用系統介面的 DNS，或用逗號分隔兩個解析器 IP。路由追蹤限 20 跳。",
          "收藏會在本機保存服務位址。手動啟動後才會定期檢查，系統匣可隱藏視窗。通知只在狀態改變時傳送。",
          "輸入與結果不寫入歷史。網路請求會送出標頭和本文，畫面可能含敏感資料。",
        ][tab]
      }}
    </p>
    <DeveloperPanel v-if="tab === 7" @busy="busy = $event" />
    <HistoryPanel v-else-if="tab === 6" @busy="busy = $event" />
    <form v-else-if="tab === 4" @submit.prevent="run">
      <label
        >位址與前綴<input
          v-model="input"
          required
          placeholder="192.0.2.1/24 或 2001:db8::1/64"
          @input="reset"
          :disabled="busy"
      /></label>
      <button class="go" :disabled="busy">計算 <Calculator /></button>
    </form>
    <form v-else @submit.prevent="run">
      <label v-if="tab === 2"
        >查詢項目<select v-model="connections" @change="reset" :disabled="busy">
          <option :value="false">介面 / 指定埠監聽</option>
          <option :value="true">所有 TCP 連線</option>
        </select></label
      >
      <label v-if="tab !== 2"
        >主機或網址<input
          required
          v-model="target"
          :disabled="busy"
          placeholder="例如 https://example.com"
          @input="reset"
      /></label>
      <template v-if="tab === 5">
        <label
          >查詢<select v-model="kind" :disabled="busy" @change="reset">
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
              {{ k === "trace" ? "路由追蹤" : k }}
            </option>
          </select></label
        >
        <label v-if="kind !== 'trace'" style="width: 190px"
          >DNS 伺服器<input
            v-model="servers"
            placeholder="系統設定"
            :disabled="busy"
            @input="reset"
        /></label>
        <label
          >顯示<select v-model="redact" :disabled="busy" @change="reset">
            <option :value="false">完整</option>
            <option :value="true">遮蔽</option>
          </select></label
        >
      </template>
      <label v-if="tab !== 1 && tab !== 5"
        >連接埠<input
          type="number"
          min="1"
          max="65535"
          v-model="port"
          :disabled="busy"
          :placeholder="tab === 2 ? '選填' : '自動'"
          @input="reset"
      /></label>
      <label v-if="tab === 3"
        >服務<select v-model="mode" @change="reset" :disabled="busy">
          <option value="tcp">TCP</option>
          <option value="http">HTTP(S)</option>
          <option value="tls">TLS</option>
        </select></label
      >
      <label v-if="diagnostic"
        >IP 版本<select v-model="family" @change="reset" :disabled="busy">
          <option value="auto">自動</option>
          <option value="ipv4">IPv4</option>
          <option value="ipv6">IPv6</option>
        </select></label
      >
      <label v-if="tab !== 2"
        >{{ tab === 5 ? "查詢逾時" : "每階段逾時"
        }}<select v-model="seconds" @change="reset" :disabled="busy">
          <option v-for="n in [2, 5, 10, 30]" :value="n">{{ n }} 秒</option>
        </select></label
      >
      <button class="go" v-if="!busy">
        {{ ["開始診斷", "開始監測", "查詢", "開始檢查", "", "查詢"][tab] }}
        <ArrowRight />
      </button>
      <button v-else type="button" class="stop" @click="stop">停止</button>
    </form>
    <p role="status" v-if="message">{{ message }}</p>
    <section v-if="diagnostic">
      <div class="top">
        <b>診斷結果</b
        ><small>{{
          busy
            ? "檢查中…"
            : report
              ? report.ms + " ms · " + summary
              : "等待開始"
        }}</small>
      </div>
      <article v-for="(name, i) in stages">
        <component :is="icons[name]" /><b>{{
          report?.steps[i]?.name || name
        }}</b>
        <template v-if="report?.steps[i]"
          ><div>
            {{ report.steps[i].detail
            }}<small
              >[{{ report.steps[i].code }}] {{ report.steps[i].hint }}</small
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
        <small>匿名報告已排除網址、主機名稱和 IP</small
        ><button :disabled="!report" @click="copy"><Copy />複製報告</button>
      </footer>
      <details v-if="report">
        <summary>預覽匿名報告</summary>
        <pre>{{ report.text }}</pre>
      </details>
    </section>
    <section v-if="tab === 1">
      <div class="top">
        <b>最近 {{ points.length }} 次　成功 {{ stats?.passed ?? 0 }} 次</b>
        <small
          >失敗率 {{ stats ? stats.failure_pct.toFixed(1) + "%" : "—" }} · RTT
          {{ rtt?.count ?? 0 }} 筆</small
        >
      </div>
      <div class="metrics">
        <div
          v-for="[label, value] in [
            ['最小', rtt?.min],
            ['平均', rtt?.mean],
            ['最大', rtt?.max],
            ['P50', rtt?.p50],
            ['P95', rtt?.p95],
            ['抖動', rtt?.jitter],
          ] as const"
        >
          <small>{{ label }}</small><b>{{ ms(value) }}</b>
        </div>
      </div>
      <div class="chart" aria-label="最近 60 筆 ICMP 回應">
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
          :title="s.detail + ' · ' + timing(s)"
        ></i>
      </div>
      <p>綠色為原生 RTT，灰色為系統 ping 成功，橘色為失敗。最新樣本在右側。</p>
      <div role="status" v-if="last">
        {{ last.name }} · {{ last.detail }} [{{ last.code }}] ·
        {{ timing(last) }}
      </div>
    </section>
    <section v-if="tab === 2 || tab === 4 || tab === 5">
      <pre>{{ info || (tab === 4 ? "等待計算" : "等待查詢") }}</pre>
    </section>
  </main>
</template>
