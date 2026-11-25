import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild-wasm";
import { WebSocket, WebSocketServer } from "ws";

const root = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const fixture = await mkdtemp(join(root, ".toolchain-check-"));
const entry = join(fixture, "frontend.tsx");

try {
  await writeFile(entry, [
    'import { createRoot } from "react-dom/client";',
    'import { Application, Graphics } from "pixi.js";',
    'import type { WebSocketServer } from "ws";',
    'export type Server = WebSocketServer;',
    'export function mount(host: HTMLElement) {',
    '  createRoot(host).render(<p>Dependency check</p>);',
    '  return { app: new Application(), shape: new Graphics() };',
    '}'
  ].join("\n"));
  const typecheck = spawnSync(process.execPath, [
    require.resolve("typescript/bin/tsc"), "--strict", "--noEmit",
    "--skipLibCheck", "--module", "ESNext", "--moduleResolution", "bundler",
    "--target", "ES2022", "--jsx", "react-jsx", entry
  ], { stdio: "inherit" });
  if (typecheck.error) throw typecheck.error;
  assert.equal(typecheck.status, 0, "TypeScript did not complete the fixture");
  const bundle = await build({
    entryPoints: [entry],
    jsx: "automatic",
    bundle: true,
    platform: "browser",
    format: "esm",
    write: false
  });
  assert.ok(bundle.outputFiles[0].contents.length > 1000, "Missing browser bundle");
  console.log("TypeScript and the WebAssembly browser bundler passed.");
} finally {
  await rm(fixture, { recursive: true, force: true });
}

const server = new WebSocketServer({ host: "127.0.0.1", port: 0 });
let client;
const deadline = setTimeout(() => {
  console.error("The local WebSocket test timed out.");
  process.exit(1);
}, 10000);
try {
  await once(server, "listening");
  server.on("connection", (peer) => {
    peer.once("message", (data) => peer.send(data));
  });
  client = new WebSocket(`ws://127.0.0.1:${server.address().port}`);
  await once(client, "open");
  const received = once(client, "message");
  client.send("offline round trip");
  const [message] = await received;
  assert.equal(message.toString(), "offline round trip");
  console.log("Local WebSocket client and server round trip passed.");
} finally {
  client?.terminate();
  for (const peer of server.clients) peer.terminate();
  await new Promise((resolve, reject) => {
    server.close((error) => error ? reject(error) : resolve());
  });
  clearTimeout(deadline);
}
