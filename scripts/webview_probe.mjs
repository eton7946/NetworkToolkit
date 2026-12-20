import { readFile } from "node:fs/promises";
import { join } from "node:path";

// WebView2 writes the actual ephemeral CDP port beneath its user data folder.
// Do not attach to an unrelated browser or an endpoint from the prior launch.
export const portFile = (profile) =>
  join(profile, "EBWebView", "DevToolsActivePort");

export async function readEndpoint(profile) {
  try {
    return await readFile(portFile(profile), "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

export async function probe(profile, previous) {
  const endpoint = await readEndpoint(profile);
  if (!endpoint) return { status: "waiting for DevToolsActivePort" };
  if (endpoint === previous) return { status: "stale endpoint" };
  const port = Number(endpoint.split("\n", 1)[0]);
  if (!Number.isInteger(port) || port < 1 || port > 65535)
    return { status: "invalid port file" };
  let pages;
  try {
    const response = await fetch("http://127.0.0.1:" + port + "/json/list", {
      signal: AbortSignal.timeout(1500),
      redirect: "error",
    });
    if (!response.ok) return { status: "discovery HTTP " + response.status };
    pages = await response.json();
  } catch (e) {
    return { status: "discovery " + (e.cause?.code ?? e.name) };
  }
  if (!Array.isArray(pages)) return { status: "invalid target list" };
  const page = pages.find((p) => {
    if (!URL.canParse(p.url)) return false;
    const { protocol, hostname } = new URL(p.url);
    return (
      hostname === "tauri.localhost" && ["http:", "https:"].includes(protocol)
    );
  });
  if (!page)
    return { status: "no Tauri page among " + pages.length + " targets" };
  if (!URL.canParse(page.webSocketDebuggerUrl))
    return { status: "no debugger socket" };
  const ws = new URL(page.webSocketDebuggerUrl);
  if (
    ws.protocol !== "ws:" ||
    !["127.0.0.1", "localhost"].includes(ws.hostname) ||
    Number(ws.port) !== port ||
    !ws.pathname.startsWith("/devtools/page/")
  )
    throw Error("Unexpected WebView debugger endpoint");
  ws.hostname = "127.0.0.1";
  return { status: "Tauri page ready", socket: ws.href };
}
