import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";

// The owner must outlive every installer and desktop process. Never probe a
// free port and rebind it later: the favorite persists the exact origin.
export async function withMonitorFixture(run) {
  const requests = [];
  const responses = [204, 503, 204];
  const server = createServer((req, res) => {
    requests.push(req.method + " " + req.url);
    res.writeHead(responses[requests.length - 1] ?? 500);
    res.end();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  try {
    const { port } = server.address();
    await run(port);
    assert.deepEqual(
      requests,
      ["HEAD /", "HEAD /", "HEAD /"],
      "Unexpected lifecycle requests",
    );
  } finally {
    const closed = once(server, "close");
    server.close();
    server.closeAllConnections();
    await closed;
  }
}

if (import.meta.main) {
  let outcome;
  await withMonitorFixture(async (port) => {
    console.log("Monitoring fixture listening on 127.0.0.1:" + port);
    const lifecycle = spawn(
      "pwsh",
      [
        "-NoProfile",
        "-File",
        "scripts/windows_lifecycle.ps1",
        "-MonitorPort",
        String(port),
      ],
      { stdio: "inherit", windowsHide: true },
    );
    outcome = await once(lifecycle, "exit");
  });
  console.log("Monitor HEAD 204, 503, 204 verified; loopback listener closed");
  const [code, signal] = outcome;
  assert.equal(code, 0, "Windows lifecycle failed: " + (signal ?? code));
}
