import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { join } from "node:path";
import { probe, readEndpoint } from "./webview_probe.mjs";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";

assert.equal(process.platform, "win32");
assert.equal(process.env.GITHUB_ACTIONS, "true");
assert.equal(process.env.NTK_RUNNER, "github-hosted");
assert.equal(process.env.GITHUB_REPOSITORY, "eton7946/NetworkToolkit");
const stage = process.argv[2];
assert(["previous", "upgrade", "keyboard", "reinstall"].includes(stage));
const route = process.argv[4];
if (stage === "keyboard") {
  assert(["SendInput", "Window"].includes(route));
  console.log("Fresh installed keyboard assessment", route);
}
const base = process.env.LOCALAPPDATA;
const file = join(
  base,
  "io.github.eton7946.networktoolkit",
  "services.sqlite3",
);
const port = Number(process.argv[3]);
assert(Number.isInteger(port) && port >= 1 && port <= 65535);
const target = "http://127.0.0.1:" + port;
if (stage !== "keyboard") console.log(stage, "checking favorite", target);

async function until(description, predicate, timeout = 15000) {
  const deadline = Date.now() + timeout;
  do {
    const result = await predicate();
    if (result) return result;
    await delay(150);
  } while (Date.now() < deadline);
  throw Error("Timeout: " + description);
}

// Only the installed app on this disposable desktop gets a debugging port.
// Use the same profile and normal SQLite directory through the upgrade.
const profile = join(base, "io.github.eton7946.networktoolkit");
const previous = await readEndpoint(profile);
const env = {
  ...process.env,
  WEBVIEW2_USER_DATA_FOLDER: profile,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0",
};
// Check the actual Windows child environment (including case-insensitive keys)
// independently of whether WebView2 honors the environment overrides.
const check = spawnSync(
  process.execPath,
  [
    "-e",
    `
  const expected = require("node:path").join(process.env.LOCALAPPDATA, "io.github.eton7946.networktoolkit");
  if (process.env.WEBVIEW2_USER_DATA_FOLDER !== expected ||
      process.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS !== "--remote-debugging-port=0") process.exit(1);
`,
  ],
  { env, windowsHide: true },
);
assert.equal(
  check.status,
  0,
  "WebView2 launch environment did not survive spawn",
);
console.log(stage, "child environment verified");
const args = stage === "keyboard" ? ["--smoke-test", "--keyboard-test"] : [];
const app = spawn(join(base, "Network Toolkit", "ntk-desktop.exe"), args, {
  env,
});
const closed = once(app, "exit");
app.stderr.resume();
app.stdout.resume();
app.on("spawn", () => console.log(stage, "started process", app.pid));
let socket;
let serial = 0;
async function command(method, params = {}) {
  const id = ++serial;
  socket.send(JSON.stringify({ id, method, params }));
  for (;;) {
    const [event] = await once(socket, "message", {
      signal: AbortSignal.timeout(5000),
    });
    const msg = JSON.parse(event.data);
    if (msg.id !== id) continue;
    assert(!msg.error, method);
    return msg.result;
  }
}
async function evaluate(expression) {
  const response = await command("Runtime.evaluate", {
    expression,
    returnByValue: true,
  });
  assert(
    !response.exceptionDetails,
    "WebView evaluation failed: " + expression,
  );
  return response.result.value;
}
const expect = (expr) => until(expr, () => evaluate(expr));
async function key(key, windowsVirtualKeyCode) {
  for (const type of ["keyDown", "keyUp"])
    await command("Input.dispatchKeyEvent", {
      type,
      key,
      code: key,
      windowsVirtualKeyCode,
      text: type === "keyDown" && key === "Enter" ? "\r" : "",
    });
}
async function logFocus(phase) {
  const state = await evaluate(`({
    documentFocused: document.hasFocus(), tag: document.activeElement.tagName,
    role: document.activeElement.getAttribute("role"),
    calculate: document.activeElement.matches("form button"),
    input: document.activeElement.matches("form input")
  })`);
  console.log(phase, state);
}
async function keyboard() {
  await command("Page.bringToFront");
  await expect(
    "document.getElementById('cidr-keyboard-trace')?.textContent === 'CIDR:0:ready'",
  );
  if (!(await evaluate("document.documentElement.lang === 'en'")))
    await evaluate("document.querySelector('.locale').click()");
  await expect("document.documentElement.lang === 'en'");
  await evaluate("document.querySelectorAll('nav button')[4].focus()");
  await key("Enter", 13);
  await expect(
    "document.querySelector('h1').textContent.includes('Offline CIDR')",
  );
  for (let i = 0; i < 4; i++) await key("Tab", 9);
  await expect(
    "document.activeElement === document.querySelector('form input')",
  );
  await command("Input.insertText", { text: "bad" });
  await logFocus("Before Tab");
  await key("Tab", 9);
  await expect("document.activeElement.matches('form button')");
  await logFocus("After Tab, before Enter");
  await expect(
    "document.getElementById('cidr-keyboard-trace').textContent === 'CIDR:1:button'",
  );
  await key("Enter", 13);
  await expect(
    "document.getElementById('cidr-keyboard-trace').textContent === 'CIDR:1:error'",
  );
  await expect(
    "document.activeElement.matches('input[aria-invalid=true]') && document.getElementById(document.activeElement.getAttribute('aria-describedby'))?.textContent.length",
  );
  await logFocus("After Enter (invalid)");
  const tree = await command("Accessibility.getFullAXTree");
  const field = tree.nodes.find(
    (n) =>
      n.role.value === "textbox" &&
      n.name?.value.includes("Address and prefix"),
  );
  assert(
    field?.description?.value &&
      field.properties.some((p) => p.name === "focused" && p.value.value),
    "Missing accessible error or focus",
  );
  await evaluate("document.activeElement.select()");
  await command("Input.insertText", { text: "192.0.2.1/31" });
  await logFocus("Before Tab");
  await key("Tab", 9);
  await expect("document.activeElement.matches('form button')");
  await logFocus("After Tab, before Enter");
  await expect(
    "document.getElementById('cidr-keyboard-trace').textContent === 'CIDR:2:button'",
  );
  await key("Enter", 13);
  await expect(
    "document.getElementById('cidr-keyboard-trace').textContent === 'CIDR:2:result'",
  );
  await expect(
    "document.activeElement.matches('pre[role=status]') && document.activeElement.innerText.includes('192.0.2.0')",
  );
  await logFocus("After Enter (valid)");
  console.log(
    "WebView keyboard: Tab/Enter, accessible CIDR error description, input and result focus passed. No spoken output test.",
  );
}
async function monitor() {
  const observer = spawn(
    "powershell.exe",
    ["-NoProfile", "-File", "scripts/observe_toasts.ps1"],
    { stdio: "inherit", windowsHide: true, timeout: 30000 },
  );
  const observed = once(observer, "exit");
  await evaluate(
    "document.querySelector('section input[type=checkbox]').click();document.querySelector('section button.go').click()",
  );
  for (const text of ["Service check failed", "Service recovered"]) {
    await expect(
      "document.querySelector('p[role=status]')?.textContent.includes('" +
        text +
        "')",
    );
    const failed = await evaluate(
      "document.querySelector('p[role=status]').textContent.includes('Notification failed')",
    );
    console.log(
      text,
      "in-app status shown; Windows submission failure reported:",
      failed,
    );
  }
  await evaluate("document.querySelector('.stop').click()");
  await expect(
    "document.querySelector('section button.go') && document.querySelectorAll('tbody tr').length===4",
  );
  if ((await observed)[0] !== 0)
    console.warn("Shell toast observation unavailable");
}
async function nativeUI() {
  const driver = spawn(
    "pwsh",
    [
      "-NoProfile",
      "-File",
      "scripts/installed_ui.ps1",
      String(app.pid),
      stage,
      String(port),
      ...(stage === "keyboard" ? [route] : []),
    ],
    {
      stdio: "inherit",
      windowsHide: true,
      timeout: stage === "keyboard" ? 90000 : 120000,
    },
  );
  const [code] = await once(driver, "exit");
  assert.equal(code, 0, stage + " native Windows UI Automation failed");
}

async function webUI(address) {
  socket = new WebSocket(address);
  await once(socket, "open", { signal: AbortSignal.timeout(5000) });
  console.log(stage, "debugger attached");
  await command("Accessibility.enable");
  await expect("document.querySelectorAll('nav button').length===8");
  console.log(stage, "installed WebView started");
  if (stage === "keyboard") {
    // Reset the completed native run before the additional debugger check.
    await command("Page.enable");
    let loaded = false;
    socket.addEventListener("message", function onLoad(event) {
      if (JSON.parse(event.data).method === "Page.loadEventFired") {
        socket.removeEventListener("message", onLoad);
        loaded = true;
      }
    });
    await command("Page.reload");
    await until("keyboard page reload", () => loaded);
    await expect(
      "document.getElementById('cidr-keyboard-trace')?.textContent === 'CIDR:0:ready'",
    );
    return keyboard();
  }
  await evaluate("document.querySelectorAll('nav button')[6].click()");
  await expect("document.querySelector('form button.go:not(:disabled)')");
  if (stage === "previous") {
    await evaluate(
      "const inputs=document.querySelectorAll('form input');inputs[0].value='" +
        target +
        "';inputs[2].value='5';for(const i of [0,2])inputs[i].dispatchEvent(new Event('input'));document.querySelector('form button.go').click()",
    );
  }
  await expect(
    "document.querySelector('section option')?.textContent.split(' · ').includes('" +
      target +
      "')",
  );
  if (stage !== "previous") {
    await expect("document.querySelector('tbody')?.innerText.includes('201')");
    console.log(stage, "favorite and seeded HTTP 201 row visible");
    if (stage === "upgrade") await monitor();
    else
      assert.equal(
        await evaluate("document.querySelectorAll('tbody tr').length"),
        4,
      );
  }
}

// Require a fresh browser owned by the exact installed process. A reused
// browser would keep its previous launch switches and invalidate this check.
function inspectBrowser() {
  const snapshot = spawnSync(
    "pwsh",
    [
      "-NoProfile",
      "-Command",
      `
   $ErrorActionPreference = "Stop"
   $app = Get-Process -Id ${app.pid}
   $web = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=${app.pid} AND Name='msedgewebview2.exe'")
   $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
   [pscustomobject]@{
     window = $app.MainWindowHandle -ne 0
     responding = $app.Responding
     elevated = $admin
     children = $web.Count
     browserPid = $web.ProcessId
     fresh = $web.Count -eq 1 -and $web[0].CreationDate -ge $app.StartTime
     debugSwitch = [bool]($web.CommandLine -match '--remote-debugging-port=')
     commandReadable = [bool]$web.CommandLine
   } | ConvertTo-Json -Compress
 `,
    ],
    { encoding: "utf8", windowsHide: true, timeout: 8000 },
  );
  assert.equal(snapshot.status, 0, "Cannot inspect installed WebView2 process");
  return JSON.parse(snapshot.stdout);
}
try {
  const deadline = Date.now() + 30000;
  const browser = await until(
    "fresh installed WebView2 process",
    async () => {
      assert.equal(app.exitCode, null, "Installed app exited early");
      const state = inspectBrowser();
      console.log(stage, state);
      return state.window && state.fresh && state;
    },
    30000,
  );
  assert(browser.commandReadable, "WebView2 command line unavailable");
  if (stage === "keyboard") {
    // Both native paths are mandatory even if debugging happens to be available.
    await nativeUI();
  }
  if (!browser.debugSwitch && stage !== "keyboard") {
    console.log(
      stage,
      "WebView2 started without the requested debug switch; exercising the installed window via UI Automation",
    );
    await nativeUI();
  } else if (browser.debugSwitch && route !== "Window") {
    let lastStatus;
    const address = await until(
      "installed WebView",
      async () => {
        assert.equal(app.exitCode, null, "Installed app exited early");
        const result = await probe(profile, previous);
        if (lastStatus !== result.status) {
          lastStatus = result.status;
          console.log(stage, lastStatus);
        }
        return result.socket;
      },
      Math.max(0, deadline - Date.now()),
    );
    try {
      await webUI(address);
    } catch (error) {
      if (stage === "keyboard" && socket?.readyState === WebSocket.OPEN)
        await logFocus("Keyboard failure").catch(() => {});
      throw error;
    }
  }
  assert.equal(app.exitCode, null, "Installed app exited before completion");
} finally {
  socket?.close();
  if (app.exitCode === null) app.kill();
  await closed;
  await delay(1800);
}

if (stage !== "keyboard") {
  const db = new DatabaseSync(file, { readOnly: stage !== "previous" });
  try {
    const service = db
      .prepare("SELECT id FROM favorites WHERE origin=? AND interval=5")
      .get(target);
    assert(service, "Missing loopback favorite");
    if (stage === "previous") {
      db.prepare(
        "INSERT INTO history(service,time,ok,ms,status) VALUES(?,1700000000,1,17,201)",
      ).run(service.id);
      console.log(
        "0.6.0 saved favorite through UI; seeded one synthetic SQLite history row",
      );
    }
    const rows = db
      .prepare("SELECT status FROM history WHERE service=? ORDER BY id")
      .all(service.id);
    assert.deepEqual(
      rows.map((r) => r.status),
      stage === "previous" ? [201] : [201, 204, 503, 204],
    );
  } finally {
    db.close();
  }
}
