import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "vite";

const server = await createServer({ mode: "desktop" });
try {
  await server.listen();
  const app = spawn("cargo", ["run", "-p", "nte-gacha-exporter-desktop"], { stdio: "inherit" });
  const [code] = await once(app, "exit");
  process.exitCode = code ?? 1;
} finally {
  await server.close();
}
