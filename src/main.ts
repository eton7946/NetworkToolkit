import { createApp, nextTick } from "vue";
import App from "./App.vue";
import "./style.css";

import { isTauri, invoke } from "@tauri-apps/api/core";
import { english } from "./i18n";

createApp(App).mount("#app");

// Explicit offline check for the packaged native webview and IPC bridge.
async function smoke() {
  const original = english.value;
  let passed = false;
  try {
    for (const en of [true, false]) {
      english.value = en;
      await nextTick();
      if (
        document.documentElement.lang !== (en ? "en" : "zh-Hant") ||
        document.querySelector("h1")?.textContent?.trim() !==
          (en ? "Network diagnosis" : "檢查網路連線") ||
        document.querySelectorAll("nav button").length !== 8
      )
        throw Error("navigation");
    }
    const result = await invoke<string>("cidr", { input: "192.0.2.1/31" });
    passed = result.includes("192.0.2.0 – 192.0.2.1");
  } finally {
    english.value = original;
    await nextTick();
    await invoke("smoke_complete", { passed });
  }
}
if (isTauri())
  invoke<boolean>("smoke_mode").then((enabled) => {
    if (enabled) void smoke();
  });
