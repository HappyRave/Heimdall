import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import adapter from "@sveltejs/adapter-static";
import { svelteTesting } from "@testing-library/svelte/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

/** @param {string} name */
const demoFile = (name) => decodeURIComponent(new URL(`./src/lib/demo/${name}`, import.meta.url).pathname).replace(/^\/(\w:)/, "$1");

// `--mode demo` builds the popup for the project site: the Tauri backend is swapped for a pretend car.
/** @type {import("vite").Plugin} */
const demoBackend = {
  name: "heimdall-demo",
  enforce: "pre",
  async resolveId(source, importer, options) {
    if (source === "@tauri-apps/api/event") return demoFile("event.ts");
    if (!importer || importer.replace(/\\/g, "/").includes("/src/lib/demo/")) return null;
    const found = await this.resolve(source, importer, { ...options, skipSelf: true });
    return found?.id.replace(/\\/g, "/").endsWith("/src/lib/api.ts") ? demoFile("api.ts") : null;
  },
};

export default defineConfig(({ mode }) => {
  const demo = mode === "demo";
  const out = demo ? "site/demo" : "build";
  return {
    plugins: [
      demo && demoBackend,
      sveltekit({
        preprocess: vitePreprocess(),
        // Tauri has no server: the app is a SPA, the site's demo is prerendered.
        adapter: adapter({ pages: out, assets: out, fallback: demo ? undefined : "index.html" }),
      }),
      svelteTesting(),
    ],
    test: {
      // Component tests opt into a DOM with `// @vitest-environment jsdom`.
      setupFiles: ["./src/test-setup.ts"],
      coverage: { include: ["src/**/*.{ts,svelte}"], exclude: ["src/**/*.test.ts"] },
    },
    clearScreen: false,
    server: {
      port: 1420,
      strictPort: true,
      host: host || "127.0.0.1",
      hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
      watch: { ignored: ["**/src-tauri/**"] },
    },
  };
});
