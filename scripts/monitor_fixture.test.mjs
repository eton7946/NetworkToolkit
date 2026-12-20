import assert from "node:assert/strict";
import { once } from "node:events";
import { createConnection } from "node:net";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { withMonitorFixture } from "./monitor_fixture.mjs";

async function checkClosed(port) {
  const client = createConnection({ host: "127.0.0.1", port });
  try {
    await assert.rejects(once(client, "connect"), { code: "ECONNREFUSED" });
  } finally {
    client.destroy();
  }
}

test("a saved origin remains live across stages even with another fixture running", async () => {
  const db = new DatabaseSync(":memory:");
  let savedPort;
  try {
    await withMonitorFixture(async (port) => {
      savedPort = port;
      assert(port > 0 && port <= 65535);
      db.exec("CREATE TABLE favorites(origin TEXT)");
      db.prepare("INSERT INTO favorites VALUES (?)").run(
        "http://127.0.0.1:" + port,
      );
      const read = () =>
        db.prepare("SELECT origin FROM favorites").get().origin;
      const sample = async (origin) =>
        (await fetch(origin, { method: "HEAD" })).status;
      assert.equal(await sample(read()), 204);
      await withMonitorFixture(async (other) => {
        assert.notEqual(other, port);
        for (const status of [204, 503, 204])
          assert.equal(await sample("http://127.0.0.1:" + other), status);
        assert.equal(await sample(read()), 503);
      });
      assert.equal(await sample(read()), 204);
    });
    await checkClosed(savedPort);
  } finally {
    db.close();
  }
});

test("a failing lifecycle propagates the error and closes its listener", async () => {
  let port;
  await assert.rejects(
    withMonitorFixture(async (assigned) => {
      port = assigned;
      throw Error("simulated install error");
    }),
    /simulated install error/,
  );
  await checkClosed(port);
});

test("rejects missing, extra or non-HEAD traffic", async () => {
  for (const methods of [
    [],
    ["HEAD", "HEAD", "HEAD", "HEAD"],
    ["HEAD", "GET", "HEAD"],
  ]) {
    await assert.rejects(
      withMonitorFixture(async (port) => {
        for (const method of methods)
          await fetch("http://127.0.0.1:" + port, { method });
      }),
      /Unexpected lifecycle requests/,
    );
  }
});
