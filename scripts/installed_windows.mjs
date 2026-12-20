import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";
import { join } from "node:path";
import { probe, readEndpoint } from "./webview_probe.mjs";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";

assert.equal(process.platform, "win32");
assert.equal(process.env.GITHUB_ACTIONS, "true");
assert.equal(process.env.NTK_RUNNER, "github-hosted");
assert.equal(process.env.GITHUB_REPOSITORY, "eton7946/NetworkToolkit");
const stage = process.argv[2];
assert(["previous", "upgrade", "reinstall"].includes(stage));
const base = process.env.LOCALAPPDATA;
const file = join(
  base,
  "io.github.eton7946.networktoolkit",
  "services.sqlite3",
);
const target = "http://127.0.0.1:49829";
const requests = [];
const server = createServer((req, res) => {
  requests.push(req.method);
  res.writeHead(requests.length === 2 ? 503 : 204);
  res.end();
});
if (stage === "upgrade") {
  server.listen(49829, "127.0.0.1");
  await once(server, "listening");
}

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
const app = spawn(join(base, "Network Toolkit", "ntk-desktop.exe"), [], {
  env: {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0",
  },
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
async function keyboard() {
  await command("Page.bringToFront");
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
  await key("Tab", 9);
  await expect("document.activeElement.matches('form button')");
  await key("Enter", 13);
  await expect(
    "document.activeElement.matches('input[aria-invalid=true]') && document.getElementById(document.activeElement.getAttribute('aria-describedby'))?.textContent.length",
  );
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
  await key("Tab", 9);
  await key("Enter", 13);
  await expect(
    "document.activeElement.matches('pre[role=status]') && document.activeElement.innerText.includes('192.0.2.0')",
  );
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
  assert.deepEqual(requests, ["HEAD", "HEAD", "HEAD"]);
  if ((await observed)[0] !== 0)
    console.warn("Shell toast observation unavailable");
}
try {
  let lastStatus;
  const address = await until(
    "installed WebView",
    async () => {
      assert.equal(app.exitCode, null, "Installed app exited early");
      assert.equal(app.signalCode, null, "Installed app terminated");
      const result = await probe(profile, previous);
      if (lastStatus !== result.status) {
        lastStatus = result.status;
        console.log(stage, lastStatus);
      }
      return result.socket;
    },
    30000,
  );
  socket = new WebSocket(address);
  await once(socket, "open", { signal: AbortSignal.timeout(5000) });
  console.log(stage, "debugger attached");
  await command("Accessibility.enable");
  await expect("document.querySelectorAll('nav button').length===8");
  console.log(stage, "installed WebView started");
  if (stage === "upgrade") await keyboard();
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
    "document.querySelector('section option')?.textContent.includes('127.0.0.1:49829')",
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
} catch (error) {
  console.error(stage, "exit code", app.exitCode, "signal", app.signalCode);
  if (app.pid && app.exitCode === null) {
    // Do not log command lines, WebView URLs, profile contents or the environment.
    spawnSync(
      "pwsh",
      [
        "-NoProfile",
        "-Command",
        `
      $app = Get-Process -Id ${app.pid} -ErrorAction Stop
      $web = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=${app.pid} AND Name='msedgewebview2.exe'")
      Write-Output "Window=$($app.MainWindowHandle -ne 0) responding=$($app.Responding) WebView2 children=$($web.Count) debugSwitch=$([bool]($web.CommandLine -match '--remote-debugging-port='))"
    `,
      ],
      { stdio: "inherit", timeout: 8000, windowsHide: true },
    );
  }
  throw error;
} finally {
  socket?.close();
  server.close();
  if (app.exitCode === null) app.kill();
  await closed;
  await delay(1800);
}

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
