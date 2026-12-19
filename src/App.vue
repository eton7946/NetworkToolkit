<script setup lang="ts">
import { ref, computed } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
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
} from "lucide-vue-next";
type Step = {
  name: string;
  ok: boolean;
  ms: number;
  detail: string;
  hint: string;
};
type Report = { steps: Step[]; text: string; ms: number };
const tabs = ["一鍵診斷", "持續 Ping", "本機資訊"];
const icons = [Globe, Radio, Plug, ShieldCheck];
const tab = ref(0),
  target = ref(""),
  port = ref<string | number>(""),
  seconds = ref(5),
  busy = ref(false),
  message = ref(""),
  info = ref("");
const report = ref<Report>(),
  points = ref<Step[]>([]);
const good = computed(() => points.value.filter((s) => s.ok));
const peak = computed(() => Math.max(1, ...good.value.map((s) => s.ms)));
const idle = [
  "解析主機位址",
  "檢查 ICMP 回應",
  "測試指定連接埠",
  "檢查狀態碼與 HTTPS 憑證",
];
let stopped = false;
function reset() {
  message.value = "";
  report.value = undefined;
  points.value = [];
  info.value = "";
}
async function stop() {
  stopped = true;
  await invoke("cancel");
}
async function run() {
  reset();
  if (!isTauri()) {
    message.value = "請在桌面應用程式中執行診斷";
    return;
  }
  stopped = false;
  busy.value = true;
  const args = {
    target: target.value.trim(),
    port: port.value !== "" ? Number(port.value) : null,
    seconds: seconds.value,
  };
  try {
    if (tab.value === 0) report.value = await invoke<Report>("diagnose", args);
    else if (tab.value === 2) info.value = await invoke<string>("local", args);
    else
      while (!stopped) {
        const s = await invoke<Step>("sample", args);
        if (stopped) break;
        points.value = [...points.value.slice(-59), s];
        await new Promise((r) => setTimeout(r, 1000));
      }
  } catch (e) {
    message.value = String(e);
  } finally {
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
    <strong><Activity /> Network Toolkit</strong><small>NTK　/　01</small>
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
        <component :is="[Network, Radio, Monitor][i]" />{{ name }}
      </button>
    </nav>
    <h1>{{ ["檢查網路連線", "追蹤連線品質", "檢視本機網路"][tab] }}</h1>
    <p>
      {{
        [
          "輸入單一主機或網址，逐項檢查連線。TCP 埠留空時沿用網址設定。",
          "每次完成後間隔一秒，顯示最近 60 筆。耗時包含 ping 程序啟動時間。",
          "留空列出介面與 IP，輸入連接埠查詢本機 TCP 監聽紀錄。",
        ][tab]
      }}
    </p>
    <form @submit.prevent="run">
      <label v-if="tab !== 2"
        >主機或網址<input
          required
          v-model="target"
          :disabled="busy"
          placeholder="例如 https://example.com"
          @input="reset"
      /></label>
      <label v-if="tab !== 1"
        >TCP 連接埠<input
          type="number"
          min="1"
          max="65535"
          v-model="port"
          :disabled="busy"
          :placeholder="tab === 2 ? '選填' : '自動'"
          @input="reset"
      /></label>
      <label v-if="tab !== 2"
        >每階段逾時<select v-model="seconds" :disabled="busy">
          <option v-for="n in [2, 5, 10, 30]" :value="n">{{ n }} 秒</option>
        </select></label
      >
      <button class="go" v-if="!busy">
        {{ ["開始診斷", "開始監測", "查詢"][tab] }} <ArrowRight />
      </button>
      <button
        v-else
        type="button"
        class="stop"
        :disabled="tab === 2"
        @click="stop"
      >
        {{ tab === 2 ? "查詢中" : "停止" }}
      </button>
    </form>
    <p role="status" v-if="message">{{ message }}</p>
    <section v-if="tab === 0">
      <div class="top">
        <b>診斷結果</b
        ><small>{{
          busy
            ? "檢查中…"
            : report
              ? report.ms +
                " ms · " +
                report.steps.filter((s) => s.ok).length +
                " / 4 通過"
              : "等待開始"
        }}</small>
      </div>
      <article v-for="(name, i) in ['DNS', 'Ping', 'TCP', 'HTTP(S)']">
        <component :is="icons[i]" /><b>{{ report?.steps[i]?.name || name }}</b>
        <template v-if="report?.steps[i]"
          ><div>
            {{ report.steps[i].detail
            }}<small>{{ report.steps[i].hint }}</small>
          </div>
          <code>{{ report.steps[i].ms }} ms</code>
          <CheckCircle2 v-if="report.steps[i].ok" class="ok" /><AlertCircle
            v-else
            class="warn"
        /></template>
        <template v-else
          ><span>{{ report ? "DNS 失敗，已略過" : idle[i] }}</span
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
        最近 {{ points.length }} 次　成功 {{ good.length }} 次　平均
        {{
          good.length
            ? Math.round(good.reduce((n, s) => n + s.ms, 0) / good.length)
            : "—"
        }}
        ms
      </div>
      <div class="chart">
        <i
          v-for="s in points"
          :class="{ miss: !s.ok }"
          :style="{
            height: s.ok ? Math.max(3, (s.ms / peak) * 100) + '%' : '8px',
          }"
          :title="s.detail + ' ' + s.ms + ' ms'"
        ></i>
      </div>
      <p>綠色為成功耗時，橘色為失敗。最高 {{ good.length ? peak : "—" }} ms</p>
    </section>
    <section v-if="tab === 2">
      <pre>{{ info || "請按查詢讀取本機資料" }}</pre>
    </section>
  </main>
</template>
