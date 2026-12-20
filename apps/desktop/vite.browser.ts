import { execFileSync, spawn } from "node:child_process";
import { join } from "node:path";
import { createInterface } from "node:readline";
import type { Plugin, WebSocketClient } from "vite";

function connect(executable: string, client: WebSocketClient) {
  const child = spawn(executable, [], { stdio: ["pipe", "pipe", "inherit"], windowsHide: true });
  const fail = (error: Error) => client.send("nte:failure", error.message);
  child.once("error", fail);
  child.stdin.on("error", fail);
  child.once("close", (code) => {
    if (code !== 0) fail(new Error(`Browser backend stopped (exit ${code})`));
  });
  createInterface({ input: child.stdout }).on("line", (line) => client.send("nte:reply", JSON.parse(line)));
  client.socket.once("close", () => child.stdin.end());
  return child.stdin;
}

export function browserBackend(root: string, target: string): Plugin {
  return {
    name: "nte-browser-backend",
    apply: (_, env) => env.command === "serve" && env.mode !== "desktop",
    configureServer(server) {
      const name = "nte-browser-backend";
      execFileSync("cargo", ["build", "--quiet", "--package", name], { cwd: root, stdio: "inherit" });
      const executable = join(target, "debug", process.platform === "win32" ? `${name}.exe` : name);
      const sessions = new WeakMap<WebSocketClient["socket"], ReturnType<typeof connect>>();
      server.ws.on("nte:invoke", (request, client) => {
        let input = sessions.get(client.socket);
        if (!input) {
          input = connect(executable, client);
          sessions.set(client.socket, input);
        }
        input.write(JSON.stringify(request) + "\n");
      });
    },
  };
}
