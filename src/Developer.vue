<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
const emit = defineEmits<{ busy: [value: boolean] }>();
const tools = [
  [
    "http",
    "HTTP API",
    "直接送出單次請求，不跟隨重新導向。回應僅顯示部分標頭與本文。",
  ],
  [
    "ws",
    "WebSocket",
    "傳送一則文字後讀取第一則回應。訊息留空只接收，完成後關閉。",
  ],
  ["json", "JSON 排版", "離線驗證並排版 JSON。"],
  ["compact", "JSON 壓縮", "離線驗證並移除 JSON 空白。"],
  [
    "ip",
    "IP 轉換",
    "輸入 IPv4、IPv6、十進位、0x 十六進位或 0b 二進位。整數前加 v6: 可指定 IPv6。",
  ],
  ["hosts", "Hosts", "唯讀顯示本機 Hosts 檔案。"],
  ["routes", "路由表", "唯讀顯示本機路由。"],
  ["arp", "ARP 快取", "唯讀顯示本機 IPv4 鄰居快取。"],
] as const;
const kind = ref("http"),
  method = ref("GET"),
  url = ref(""),
  headers = ref(""),
  body = ref(""),
  result = ref(""),
  error = ref(""),
  busy = ref(false),
  seconds = ref(5);
const network = computed(() => ["http", "ws"].includes(kind.value));
const local = computed(() => ["routes", "arp", "hosts"].includes(kind.value));
let stopped = false,
  cancellation: Promise<void> | undefined;
function clear() {
  headers.value = "";
  body.value = "";
  url.value = "";
  method.value = "GET";
  invalidate();
}
function invalidate() {
  result.value = "";
  error.value = "";
}
function stop() {
  stopped = true;
  cancellation = invoke<void>("cancel").catch(() => {
    error.value = "取消失敗";
  });
}
async function execute() {
  if (busy.value) return;
  invalidate();
  if (!isTauri()) {
    error.value = "請在桌面版使用";
    return;
  }
  busy.value = true;
  emit("busy", true);
  stopped = false;
  cancellation = undefined;
  try {
    const id = await invoke<number>("begin");
    if (stopped) return;
    const input = {
      url: url.value,
      method: kind.value === "http" ? method.value : "",
      headers: headers.value,
      body: body.value,
    };
    const response = await invoke<string>("developer", {
      id,
      kind: kind.value,
      input,
      seconds: seconds.value,
    });
    result.value = response || "沒有資料";
  } catch (e) {
    error.value = String(e);
  } finally {
    if (stopped) {
      await cancellation;
      result.value = "";
      error.value = error.value.includes("取消失敗") ? error.value : "已取消";
    }
    busy.value = false;
    emit("busy", false);
  }
}
</script>
<template>
  <form @submit.prevent="execute" @input="invalidate" autocomplete="off">
    <label
      >工具<select v-model="kind" :disabled="busy" @change="clear">
        <option v-for="[key, name] in tools" :value="key">{{ name }}</option>
      </select></label
    >
    <label v-if="kind === 'http'"
      >方法<select v-model="method" :disabled="busy">
        <option
          v-for="name in [
            'GET',
            'HEAD',
            'POST',
            'PUT',
            'PATCH',
            'DELETE',
            'OPTIONS',
          ]"
        >
          {{ name }}
        </option>
      </select></label
    >
    <label v-if="network" class="endpoint"
      >網址<input
        type="url"
        v-model="url"
        :disabled="busy"
        required
        :placeholder="
          kind === 'http' ? 'https://example.com' : 'wss://example.com'
        "
    /></label>
    <label v-if="network"
      >限時（秒）<input
        type="number"
        min="1"
        max="60"
        required
        v-model="seconds"
        :disabled="busy"
    /></label>
    <small>{{ tools.find((t) => t[0] === kind)?.[2] }}</small>
    <label class="wide" v-if="kind === 'http'"
      >請求標頭（選填，每行一組）<textarea
        v-model="headers"
        rows="2"
        :disabled="busy"
        placeholder="Content-Type: application/json"
        spellcheck="false"
      />
    </label>
    <label class="wide" v-if="!local"
      >{{ kind === "http" ? "請求本文" : kind === "ws" ? "文字訊息" : "輸入"
      }}<textarea
        v-model="body"
        :rows="network ? 3 : 6"
        :required="!network"
        :disabled="busy"
        spellcheck="false"
      />
    </label>
    <button v-if="!busy" class="go">
      {{ network ? "傳送" : local ? "讀取" : "轉換" }}
    </button>
    <button v-else type="button" class="stop" @click="stop">停止</button>
    <button type="button" @click="clear" :disabled="busy">清除</button>
  </form>
  <section>
    <div class="top">
      <b>結果</b
      ><small role="status">{{
        busy ? "執行中…" : error || (result ? "已完成" : "等待開始")
      }}</small>
    </div>
    <pre tabindex="0" v-if="result">{{ result }}</pre>
  </section>
</template>
<style scoped>
form {
  flex-wrap: wrap;
}
label:first-child {
  flex: 0 0 162px;
}
.endpoint {
  flex: 1;
  min-width: 200px;
}
.wide,
form small {
  flex: 0 0 100%;
}
textarea {
  display: block;
  width: 100%;
  margin-top: 6px;
  resize: vertical;
  background: #f8fafd;
  color: inherit;
  border: 1px solid #cdd8e6;
  border-radius: 8px;
  padding: 10px;
  font: 14px/1.5 monospace;
}
pre {
  overflow: auto;
  max-height: 420px;
}
</style>
