<script setup lang="ts">
import { t, english, diagnosticText } from "./i18n";
import { ref, computed, onMounted, onUnmounted } from "vue";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
type Favorite = {
  id: number;
  origin: string;
  mode: string;
  interval: number;
  total: number;
  passed: number;
};
type Entry = { time: number; ok: boolean; ms: number; status: number | null };
type Traffic = { name: string; rx: string; tx: string };
// The panel stays mounted while hidden so monitoring survives tab switches.
const props = defineProps<{ visible: boolean }>();
const items = ref<Favorite[]>([]),
  entries = ref<Entry[]>([]),
  selected = ref(0),
  target = ref(""),
  port = ref<number | string>(""),
  mode = ref("http"),
  interval = ref(60),
  notify = ref(false),
  running = ref(false),
  message = ref(""),
  confirmDelete = ref(false),
  pending = ref(false);
const current = computed(() =>
  items.value.find((s) => s.id === selected.value),
);
const counters = ref<Traffic[]>([]),
  unavailable = ref(false);
let disposed = false,
  timer: number | undefined;
async function refreshTraffic() {
  if (!props.visible) {
    if (!disposed) timer = window.setTimeout(refreshTraffic, 3000);
    return;
  }
  try {
    counters.value = await invoke<Traffic[]>("traffic");
    unavailable.value = !counters.value.length;
  } catch {
    unavailable.value = true;
  }
  if (!disposed) timer = window.setTimeout(refreshTraffic, 3000);
}
async function refresh(id = selected.value) {
  const services = await invoke<Favorite[]>("list_services");
  if (disposed) return;
  items.value = services;
  const next = services.find((s) => s.id === id) ?? services[0];
  selected.value = next?.id ?? 0;
  const rows = next
    ? await invoke<Entry[]>("service_history", { service: next.id })
    : [];
  if (selected.value === (next?.id ?? 0)) entries.value = rows;
}
async function action(fn: () => Promise<void>) {
  pending.value = true;
  message.value = "";
  confirmDelete.value = false;
  try {
    await fn();
  } catch (e) {
    message.value = diagnosticText(String(e));
  } finally {
    pending.value = false;
  }
}
onMounted(() => {
  if (!isTauri()) {
    message.value = t(
      "請在桌面版使用監控",
      "Open the desktop app to monitor services",
    );
    return;
  }
  void refreshTraffic();
  void action(() => refresh());
});
onUnmounted(() => {
  disposed = true;
  clearTimeout(timer);
});
function save() {
  void action(async () => {
    const id = await invoke<number>("save_service", {
      target: target.value,
      port: port.value === "" ? null : Number(port.value),
      mode: mode.value,
      interval: interval.value,
    });
    await refresh(id);
    message.value = t("已儲存收藏與間隔", "Favorite and interval saved");
  });
}
function remove() {
  void action(async () => {
    await invoke("remove_service", { service: selected.value });
    await refresh();
  });
}
function download(format: string) {
  void action(async () => {
    const path = await invoke<string>("export_history", {
      service: selected.value,
      format,
    });
    message.value = t("已匯出至 ", "Exported to ") + path;
  });
}
let stopping = false;
let monitored = 0;
async function start() {
  if (!current.value || running.value) return;
  running.value = true;
  stopping = false;
  monitored = current.value.id;
  message.value = "";
  confirmDelete.value = false;
  try {
    const updates = new Channel<{
      delivered: boolean;
      changed: boolean;
      ok: boolean;
    }>();
    updates.onmessage = ({ delivered, changed, ok }) => {
      if (notify.value && changed && !stopping)
        message.value = ok
          ? t("監控服務已恢復", "Service recovered")
          : t("監控服務檢查失敗", "Service check failed");
      if (!delivered)
        message.value += " · " + t("系統通知傳送失敗", "Notification failed");
      if (!stopping)
        void refresh().catch(
          (e) => (message.value = diagnosticText(String(e))),
        );
    };
    await invoke("follow", {
      service: monitored,
      notify: notify.value,
      english: english.value,
      updates,
    });
  } catch (e) {
    message.value = stopping
      ? t("監控已停止", "Monitoring stopped")
      : String(e);
  } finally {
    running.value = false;
  }
}
async function stop() {
  stopping = true;
  try {
    await invoke("unfollow", { service: monitored });
  } catch (e) {
    message.value = diagnosticText(String(e));
    stopping = false;
  }
}
</script>
<template>
  <form @submit.prevent="save">
    <label
      >{{ t("服務根網址或主機", "Service origin or host")
      }}<input
        v-model="target"
        :disabled="running || pending"
        placeholder="https://example.com"
        required
    /></label>
    <label
      >{{ t("埠", "Port")
      }}<input
        type="number"
        min="1"
        max="65535"
        v-model="port"
        :disabled="running || pending"
        :placeholder="t('自動', 'Auto')"
    /></label>
    <label
      >{{ t("服務", "Service")
      }}<select v-model="mode" :disabled="running || pending">
        <option value="http">HTTP(S)</option>
        <option value="tcp">TCP</option>
        <option value="tls">TLS</option>
      </select></label
    >
    <label
      >{{ t("間隔（秒）", "Interval (s)")
      }}<input
        v-model="interval"
        type="number"
        min="5"
        max="3600"
        required
        :disabled="running || pending"
    /></label>
    <button class="go" :disabled="running || pending">
      {{ t("儲存收藏", "Save favorite") }}
    </button>
  </form>
  <p role="status" v-if="message">{{ message }}</p>
  <section v-if="current">
    <div class="top">
      <label
        >{{ t("已收藏服務", "Favorites")
        }}<select
          v-model="selected"
          :disabled="running || pending"
          @change="action(() => refresh())"
        >
          <option v-for="s in items" :key="s.id" :value="s.id">
            {{ s.mode.toUpperCase() }} · {{ s.origin }} · {{ s.interval }}
            {{ t("秒", "s") }}
          </option>
        </select></label
      >
      <label
        ><input type="checkbox" v-model="notify" :disabled="running" />{{
          t("狀態通知", "Notify me")
        }}</label
      >
      <button v-if="running" class="stop" @click="stop">
        {{ t("停止監控", "Stop monitoring") }}
      </button>
      <button v-else class="go" :disabled="pending" @click="start">
        {{ t("開始監控", "Start monitoring") }}
      </button>
    </div>
    <div class="top">
      <b
        >{{ t("可用率", "Availability") }}
        {{
          current.total
            ? ((100 * current.passed) / current.total).toFixed(1) + "%"
            : "—"
        }}</b
      >
      <small
        >{{ current.passed }} / {{ current.total }}
        {{ t("次通過 · 最近 1,000 筆", "passed · last 1,000 checks") }}</small
      >
      <button :disabled="running || pending" @click="confirmDelete = true">
        {{ t("刪除收藏", "Delete favorite") }}
      </button>
    </div>
    <div class="top" v-if="confirmDelete">
      {{
        t("一併刪除這個服務的歷史？", "Delete this favorite and its history?")
      }}
      <button @click="confirmDelete = false">
        {{ t("取消", "Cancel") }}</button><button class="stop" @click="remove">
        {{ t("確認刪除", "Confirm deletion") }}
      </button>
    </div>
    <div class="history" tabindex="0" v-if="entries.length">
      <table>
        <thead>
          <tr>
            <th>{{ t("本機時間", "Local time") }}</th>
            <th>{{ t("結果", "Result") }}</th>
            <th>{{ t("總耗時", "Elapsed") }}</th>
            <th>HTTP</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="e in entries">
            <td>{{ new Date(e.time * 1000).toLocaleString() }}</td>
            <td :class="e.ok ? 'ok' : 'warn'">
              {{ e.ok ? t("通過", "Passed") : t("失敗", "Failed") }}
            </td>
            <td>{{ e.ms }} ms</td>
            <td>{{ e.status ?? "—" }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <footer>
      <small>{{
        t("匿名匯出，不含服務位址", "Exports omit service addresses")
      }}</small><button
        v-for="f in ['csv', 'json', 'html']"
        @click="download(f)"
        :disabled="!entries.length || pending"
      >
        {{ f.toUpperCase() }}
      </button>
    </footer>
  </section>
  <section>
    <div class="top">
      <b>{{ t("介面流量", "Interface traffic") }}</b><small>{{
        t(
          "系統累積位元組 · 每 3 秒更新",
          "Cumulative bytes · updated every 3 seconds",
        )
      }}</small>
    </div>
    <p v-if="unavailable">
      {{ t("系統未提供流量計數器", "Traffic counters unavailable") }}
    </p>
    <table v-else>
      <thead>
        <tr>
          <th>{{ t("介面", "Interface") }}</th>
          <th>{{ t("接收 RX", "Received RX") }}</th>
          <th>{{ t("傳送 TX", "Sent TX") }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="i in counters">
          <td>{{ i.name }}</td>
          <td>{{ BigInt(i.rx).toLocaleString() }}</td>
          <td>{{ BigInt(i.tx).toLocaleString() }}</td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
<style scoped>
.history {
  max-height: 230px;
  overflow: auto;
}
table {
  width: 100%;
  text-align: left;
  font-variant-numeric: tabular-nums;
  border-collapse: collapse;
}
td,
th {
  padding: 8px;
  border-top: 1px solid #e7ecf2;
}
input[type="checkbox"] {
  display: inline-block;
  width: auto;
  height: auto;
  margin-right: 6px;
}
.top {
  align-items: end;
}
p {
  overflow-wrap: anywhere;
}
</style>
