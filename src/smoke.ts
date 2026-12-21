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
      // Foreground cancellation (Stop on other tabs) must not end monitoring.
      if (samples.length === 1) void invoke("cancel");
      if (samples.length === expected.length) resolve();
    };
  });
  const stopped = invoke("follow", {
    service,
    notify: false,
    updates,
  }).then(
    () => false,
    (error) => String(error).includes("[Cancelled]"),
  );
  try {
    await bounded(received, 15000);
  } finally {
    await bounded(invoke("unfollow", { service }));
  }
  if (
    !(await bounded(stopped)) ||
    samples.length !== expected.length ||
    samples.some((s, i) => s.ok !== expected[i] || s.changed !== i > 0)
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
  if (
    rows
      .reverse()
      .map((r) => r.status)
      .join() !== "204,503,204,204"
  )
    throw Error("monitor history");
}

// Passive test-only evidence for WebView2 hosts without a debugger. Never
// synthesize events, move focus or expose field contents to the test driver.
export function observeCidrKeyboard() {
  const marker = document.createElement("span");
  marker.id = "cidr-keyboard-trace";
  marker.style.cssText = "position:fixed;bottom:0;left:0;pointer-events:none";
  // Capture delivery before applying the stricter navigation predicates below.
  // Store only fixed categories, never the typed key or the field contents.
  const delivery = document.createElement("span");
  delivery.style.cssText =
    "position:fixed;bottom:2em;left:0;pointer-events:none";
  document.body.append(marker, delivery);
  let down = "none";
  let up = "none";
  function describeTarget(target: EventTarget | null) {
    if (!(target instanceof Element)) return "other";
    if (target.matches("form input")) return "input";
    if (target.matches("form button.go")) return "button";
    if (target.matches("pre[role=status]")) return "result";
    return "other";
  }
  function report() {
    const focus = document.hasFocus()
      ? describeTarget(document.activeElement)
      : "blurred";
    delivery.textContent = "Keys:" + focus + ":" + down + ":" + up;
  }
  function receipt(event: KeyboardEvent) {
    if (!event.isTrusted) return;
    const key =
      event.key === "Tab" ? "tab" : event.key === "Enter" ? "enter" : "other";
    const detail = key + "-" + describeTarget(event.target);
    if (event.type === "keydown") {
      down = detail;
      up = "none";
    } else up = detail;
    report();
  }
  window.addEventListener("keydown", receipt, true);
  window.addEventListener("keyup", receipt, true);
  for (const type of ["focus", "blur", "focusin"])
    window.addEventListener(type, report, true);
  report();
  let round = 0;
  let phase = "ready";
  function record(next: string) {
    phase = next;
    marker.textContent = "CIDR:" + round + ":" + phase;
  }
  record("ready");
  document.addEventListener(
    "keydown",
    (event) => {
      const active = document.activeElement;
      if (
        !event.isTrusted ||
        event.repeat ||
        event.target !== active ||
        !document
          .querySelector("nav button[aria-current=page]")
          ?.textContent?.trim()
          .endsWith("CIDR")
      )
        return;
      if (
        event.key === "Tab" &&
        !event.shiftKey &&
        active?.matches("form input")
      ) {
        round++;
        record("tab");
      } else if (
        event.key === "Enter" &&
        phase === "button" &&
        active?.matches("form button.go")
      ) {
        record("enter");
      }
    },
    true,
  );
  document.addEventListener(
    "focusin",
    (event) => {
      const active = document.activeElement;
      if (!event.isTrusted || event.target !== active) return;
      if (phase === "tab")
        record(active?.matches("form button.go") ? "button" : "unexpected");
      else if (phase === "enter") {
        if (active?.matches("form input[aria-invalid=true]")) record("error");
        else if (active?.matches("pre[role=status]")) record("result");
        else record("unexpected");
      } else if (phase === "button") record("unexpected");
    },
    true,
  );
}
