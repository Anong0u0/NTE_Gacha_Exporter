import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { browserBackend } from "./vite.browser";

type CargoMetadata = {
  target_directory: string;
  packages: Array<{
    name: string;
    version: string;
  }>;
};

function readWorkspace() {
  const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
  const raw = execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
    cwd: projectRoot,
    encoding: "utf8",
  });
  const metadata = JSON.parse(raw) as CargoMetadata;
  const desktopPackage = metadata.packages.find((pkg) => pkg.name === "nte-gacha-exporter-desktop");
  if (!desktopPackage) {
    throw new Error("Cargo metadata missing nte-gacha-exporter-desktop package");
  }
  return { projectRoot, target: metadata.target_directory, version: desktopPackage.version };
}

const { projectRoot, target, version } = readWorkspace();

export default defineConfig({
  plugins: [vue(), browserBackend(projectRoot, target)],
  clearScreen: false,
  define: {
    __NTE_APP_VERSION__: JSON.stringify(version),
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules/echarts")) return "charts";
          if (id.includes("node_modules/vue")) return "vue";
          if (id.includes("node_modules/lucide-vue-next")) return "icons";
        },
      },
    },
  },
  server: {
    port: 5173,
    strictPort: true,
  },
});
