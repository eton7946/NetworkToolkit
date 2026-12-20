import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { portFile, probe, readEndpoint } from "./webview_probe.mjs";

async function fixture(t) {
  const dir = await mkdtemp(join(tmpdir(), "ntk-probe-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  await mkdir(join(dir, "EBWebView"));
  return dir;
}

test("waits for a new WebView endpoint instead of attaching to stale or partial files", async (t) => {
  const dir = await fixture(t);
  assert.equal(await readEndpoint(dir), null);
  assert.match((await probe(dir, null)).status, /waiting/);
  await writeFile(portFile(dir), "99999");
  assert.match((await probe(dir, null)).status, /invalid/);
  const old = "49192\r\n/devtools/browser/previous";
  await writeFile(portFile(dir), old);
  assert.match((await probe(dir, old)).status, /stale/);
});

test("distinguishes discovery failures and accepts only this Tauri page on loopback", async (t) => {
  const dir = await fixture(t);
  let status = 503,
    body = "";
  const server = createServer((req, res) => {
    assert.equal(req.url, "/json/list");
    res.writeHead(status);
    res.end(body);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const port = server.address().port;
  await writeFile(portFile(dir), port + "\r\n/devtools/browser/active");
  assert.equal((await probe(dir, null)).status, "discovery HTTP 503");
  status = 200;
  assert.match((await probe(dir, null)).status, /SyntaxError/);
  const url = "http://tauri.localhost/";
  const socket = "ws://127.0.0.1:" + port + "/devtools/page/42";
  body = JSON.stringify([
    { url: url + "unrelated", webSocketDebuggerUrl: "ws://example.org/" },
  ]);
  await assert.rejects(probe(dir, null), /Unexpected WebView/);
  body = JSON.stringify([
    { url: "http://example.org/tauri.localhost", webSocketDebuggerUrl: socket },
  ]);
  assert.match((await probe(dir, null)).status, /no Tauri page/);
  body = JSON.stringify([{ url, webSocketDebuggerUrl: socket }]);
  assert.equal((await probe(dir, null)).socket, socket);
  await new Promise((resolve) => server.close(resolve));
  assert.match((await probe(dir, null)).status, /ECONNREFUSED/);
});
