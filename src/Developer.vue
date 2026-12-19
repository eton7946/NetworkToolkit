<script setup lang="ts">
import { t, diagnosticText } from "./i18n";
import { computed, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
const emit = defineEmits<{ busy: [value: boolean] }>();
const tools = computed(
  () =>
    [
      [
        "http",
        "HTTP API",
        t(
          "直接送出單次請求，不跟隨重新導向。回應僅顯示部分標頭與本文。",
          "Send one request without following redirects. Shows selected headers and the response body.",
        ),
      ],
      [
        "ws",
        "WebSocket",
        t(
          "傳送一則文字後讀取第一則回應。訊息留空只接收，完成後關閉。",
          "Send one text message, read the first reply and close. Leave blank to receive only.",
        ),
      ],
      [
        "json",
        t("JSON 排版", "Format JSON"),
        t("離線驗證並排版 JSON。", "Validate and format JSON offline."),
      ],
      [
        "compact",
        t("JSON 壓縮", "Minify JSON"),
        t(
          "離線驗證並移除 JSON 空白。",
          "Validate and remove JSON whitespace offline.",
        ),
      ],
      [
        "ip",
        t("IP 轉換", "Convert IP"),
        t(
          "輸入 IPv4、IPv6、十進位、0x 十六進位或 0b 二進位。整數前加 v6: 可指定 IPv6。",
          "Enter an IP or decimal, 0x hex or 0b binary number. Prefix an integer with v6: for IPv6.",
        ),
      ],
      [
        "hosts",
        "Hosts",
        t("唯讀顯示本機 Hosts 檔案。", "Read the local Hosts file."),
      ],
      [
        "routes",
        t("路由表", "Routes"),
        t("唯讀顯示本機路由。", "Read the local routing table."),
      ],
      [
        "arp",
        t("ARP 快取", "ARP cache"),
        t(
          "唯讀顯示本機 IPv4 鄰居快取。",
          "Read the local IPv4 neighbor cache.",
        ),
      ],
    ] as const,
);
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
    error.value = t("取消失敗", "Cancellation failed");
  });
}
async function execute() {
  if (busy.value) return;
  invalidate();
  if (!isTauri()) {
    error.value = t("請在桌面版使用", "Open the desktop app");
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
    result.value = response || t("沒有資料", "No data");
  } catch (e) {
    error.value = diagnosticText(String(e));
  } finally {
    if (stopped) {
      await cancellation;
      result.value = "";
      error.value = error.value.includes(t("取消失敗", "Cancellation failed"))
        ? error.value
        : t("已取消", "Cancelled");
    }
    busy.value = false;
    emit("busy", false);
  }
}
</script>
<template>
  <form @submit.prevent="execute" @input="invalidate" autocomplete="off">
    <label
      >{{ t("工具", "Tool")
      }}<select v-model="kind" :disabled="busy" @change="clear">
        <option v-for="[key, name] in tools" :value="key">{{ name }}</option>
      </select></label
    >
    <label v-if="kind === 'http'"
      >{{ t("方法", "Method")
      }}<select v-model="method" :disabled="busy">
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
      >{{ t("網址", "URL")
      }}<input
        type="url"
        v-model="url"
        :disabled="busy"
        required
        :placeholder="
          kind === 'http' ? 'https://example.com' : 'wss://example.com'
        "
    /></label>
    <label v-if="network"
      >{{ t("限時（秒）", "Timeout (s)")
      }}<input
        type="number"
        min="1"
        max="60"
        required
        v-model="seconds"
        :disabled="busy"
    /></label>
    <small>{{ tools.find((t) => t[0] === kind)?.[2] }}</small>
    <label class="wide" v-if="kind === 'http'"
      >{{
        t(
          "請求標頭（選填，每行一組）",
          "Request headers (optional, one per line)",
        )
      }}<textarea
        v-model="headers"
        rows="2"
        :disabled="busy"
        placeholder="Content-Type: application/json"
        spellcheck="false"
      />
    </label>
    <label class="wide" v-if="!local"
      >{{
        kind === "http"
          ? t("請求本文", "Request body")
          : kind === "ws"
            ? t("文字訊息", "Text message")
            : t("輸入", "Input")
      }}<textarea
        v-model="body"
        :rows="network ? 3 : 6"
        :required="!network"
        :disabled="busy"
        spellcheck="false"
      />
    </label>
    <button v-if="!busy" class="go">
      {{
        network
          ? t("傳送", "Send")
          : local
            ? t("讀取", "Read")
            : t("轉換", "Convert")
      }}
    </button>
    <button v-else type="button" class="stop" @click="stop">
      {{ t("停止", "Stop") }}
    </button>
    <button type="button" @click="clear" :disabled="busy">
      {{ t("清除", "Clear") }}
    </button>
  </form>
  <section>
    <div class="top">
      <b>{{ t("結果", "Result") }}</b><small role="status">{{
        busy
          ? t("執行中…", "Running…")
          : error || (result ? t("已完成", "Done") : t("等待開始", "Ready"))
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
