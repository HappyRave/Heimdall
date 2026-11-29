import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

/** @param {string} name */
const demoFile = (name) => decodeURIComponent(new URL(`./src/lib/demo/${name}`, import.meta.url).pathname).replace(/^\/(\w:)/, "$1");

// `--mode demo` builds the popup for the project site: the Tauri backend is swapped for a pretend car.
/** @type {import("vite").Plugin} */
const demo = {
  name: "heimdall-demo",
  enforce: "pre",
  async resolveId(source, importer, options) {
    if (source === "@tauri-apps/api/event") return demoFile("event.ts");
    if (!importer || importer.replace(/\\/g, "/").includes("/src/lib/demo/")) return null;
    const found = await this.resolve(source, importer, { ...options, skipSelf: true });
    return found?.id.replace(/\\/g, "/").endsWith("/src/lib/api.ts") ? demoFile("api.ts") : null;
  },
};

// https://vite.dev/config/
export default defineConfig(({ mode }) => ({
  plugins: [mode === "demo" && demo, sveltekit()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
