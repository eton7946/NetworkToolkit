import { Channel, invoke } from "@tauri-apps/api/core";

async function bounded<T>(job: Promise<T>, ms = 3000): Promise<T> {
  let timer: number | undefined;
  try {
    return await Promise.race([
      job,
      new Promise<never>((_, reject) => {
        timer = window.setTimeout(() => reject(Error("IPC timeout")), ms);
      }),
    ]);
  } finally {
    window.clearTimeout(timer);
  }
}

type Update = { ok: boolean; changed: boolean };

async function monitor(service: number, expected: boolean[]) {
  const updates = new Channel<Update>();
  const samples: Update[] = [];
  const received = new Promise<void>((resolve) => {
    updates.onmessage = (sample) => {
      samples.push(sample);
      if (samples.length === expected.length) resolve();
    };
  });
  const id = await bounded(invoke<number>("begin"));
  const stopped = invoke("follow", { id, service, notify: false, updates }).then(
    () => false,
    (error) => String(error).includes("[Cancelled]"),
  );
  try {
    await bounded(received, 15000);
  } finally {
    await bounded(invoke("cancel"));
  }
  if (
    !(await bounded(stopped)) ||
    samples.length !== expected.length ||
    samples.some((s, i) => s.ok !== expected[i] || s.changed !== (i > 0))
  )
    throw Error("monitor transitions or cancellation");
}

export async function checkService(port: number) {
  const target = "http://127.0.0.1:" + port;
  const invalid = await bounded(
    invoke("diagnose", {}).then(
      () => false,
      (error) => String(error).includes("missing required key"),
    ),
  );
  if (!invalid) throw Error("missing diagnosis arguments");
  const report = await bounded(
    invoke<{ steps: { http_status: number | null }[] }>("diagnose", {
      id: await bounded(invoke("begin")),
      target,
      plan: { mode: "http", family: "auto" },
      seconds: 2,
    }),
  );
  if (!report.steps.some((s) => s.http_status === 204))
    throw Error("valid diagnosis");
  const service = await bounded(
    invoke<number>("save_service", { target, mode: "http", interval: 5 }),
  );
  await monitor(service, [true, false, true]);
  await monitor(service, [true]);
  const rows = await bounded(
    invoke<{ status: number }[]>("service_history", { service }),
  );
  if (rows.reverse().map((r) => r.status).join() !== "204,503,204,204")
    throw Error("monitor history");
}
