import { createApp, nextTick } from "vue";
import App from "./App.vue";
import "./style.css";

import { isTauri, invoke } from "@tauri-apps/api/core";
import { english } from "./i18n";

import { checkService, observeCidrKeyboard } from "./smoke";

createApp(App).mount("#app");

async function smoke(port: number) {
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
        document.querySelectorAll("nav button").length !== 8 ||
        // The mounted monitor panel must stay hidden on other tabs.
        [...document.querySelectorAll("form")].filter(
          (form) => form.getClientRects().length,
        ).length !== 1
      )
        throw Error("navigation");
    }
    if (port) await checkService(port);
    const result = await invoke<string>("cidr", { input: "192.0.2.1/31" });
    passed = result.includes("192.0.2.0 – 192.0.2.1");
  } finally {
    english.value = original;
    await nextTick();
    await invoke("smoke_complete", { passed });
  }
}
if (isTauri())
  invoke<number | "keyboard" | null>("smoke_request").then((request) => {
    if (request === "keyboard") observeCidrKeyboard();
    else if (request !== null) void smoke(request);
  });
