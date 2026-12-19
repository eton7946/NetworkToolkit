<script setup lang="ts">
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
const emit = defineEmits<{ busy: [value: boolean] }>();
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
    message.value = String(e);
  } finally {
    pending.value = false;
  }
}
onMounted(() => {
  if (!isTauri()) {
    message.value = "請在桌面版使用監控";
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
    message.value = "已儲存收藏與間隔";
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
    message.value = "已匯出至 " + path;
  });
}
let stopping = false;
async function start() {
  if (!current.value || running.value) return;
  running.value = true;
  stopping = false;
  emit("busy", true);
  message.value = "";
  confirmDelete.value = false;
  try {
    const id = await invoke<number>("begin");
    if (stopping) return;
    const updates = new Channel<boolean>();
    updates.onmessage = (delivered) => {
      if (!delivered) message.value = "系統通知傳送失敗";
      if (!stopping) void refresh().catch((e) => (message.value = String(e)));
    };
    await invoke("follow", {
      id,
      service: selected.value,
      notify: notify.value,
      updates,
    });
  } catch (e) {
    message.value = stopping ? "監控已停止" : String(e);
  } finally {
    running.value = false;
    emit("busy", false);
  }
}
async function stop() {
  stopping = true;
  try {
    await invoke("cancel");
  } catch (e) {
    message.value = String(e);
    stopping = false;
  }
}
</script>
<template>
  <form @submit.prevent="save">
    <label
      >服務根網址或主機<input
        v-model="target"
        :disabled="running || pending"
        placeholder="https://example.com"
        required
    /></label>
    <label
      >埠<input
        type="number"
        min="1"
        max="65535"
        v-model="port"
        :disabled="running || pending"
        placeholder="自動"
    /></label>
    <label
      >服務<select v-model="mode" :disabled="running || pending">
        <option value="http">HTTP(S)</option>
        <option value="tcp">TCP</option>
        <option value="tls">TLS</option>
      </select></label
    >
    <label
      >間隔（秒）<input
        v-model="interval"
        type="number"
        min="5"
        max="3600"
        required
        :disabled="running || pending"
    /></label>
    <button class="go" :disabled="running || pending">儲存收藏</button>
  </form>
  <p role="status" v-if="message">{{ message }}</p>
  <section v-if="current">
    <div class="top">
      <label
        >已收藏服務<select
          v-model="selected"
          :disabled="running || pending"
          @change="action(() => refresh())"
        >
          <option v-for="s in items" :key="s.id" :value="s.id">
            {{ s.mode.toUpperCase() }} · {{ s.origin }} · {{ s.interval }} 秒
          </option>
        </select></label
      >
      <label
        ><input
          type="checkbox"
          v-model="notify"
          :disabled="running"
        />狀態通知</label
      >
      <button v-if="running" class="stop" @click="stop">停止監控</button>
      <button v-else class="go" :disabled="pending" @click="start">
        開始監控
      </button>
    </div>
    <div class="top">
      <b
        >可用率
        {{
          current.total
            ? ((100 * current.passed) / current.total).toFixed(1) + "%"
            : "—"
        }}</b
      >
      <small
        >{{ current.passed }} / {{ current.total }} 次通過 · 最近 1,000
        筆</small
      >
      <button :disabled="running || pending" @click="confirmDelete = true">
        刪除收藏
      </button>
    </div>
    <div class="top" v-if="confirmDelete">
      一併刪除這個服務的歷史？
      <button @click="confirmDelete = false">取消</button
      ><button class="stop" @click="remove">確認刪除</button>
    </div>
    <div class="history" v-if="entries.length">
      <table>
        <thead>
          <tr>
            <th>本機時間</th>
            <th>結果</th>
            <th>總耗時</th>
            <th>HTTP</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="e in entries">
            <td>{{ new Date(e.time * 1000).toLocaleString() }}</td>
            <td :class="e.ok ? 'ok' : 'warn'">{{ e.ok ? "通過" : "失敗" }}</td>
            <td>{{ e.ms }} ms</td>
            <td>{{ e.status ?? "—" }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <footer>
      <small>匿名匯出，不含服務位址</small
      ><button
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
      <b>介面流量</b><small>系統累積位元組 · 每 3 秒更新</small>
    </div>
    <p v-if="unavailable">系統未提供流量計數器</p>
    <table v-else>
      <thead>
        <tr>
          <th>介面</th>
          <th>接收 RX</th>
          <th>傳送 TX</th>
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
