// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import process from "node:process";

// `pnpm build:demo` writes the site's demo popup next to the site instead of the Tauri bundle.
const demo = process.env.npm_lifecycle_event === "build:demo";

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      pages: demo ? "site/demo" : "build",
      assets: demo ? "site/demo" : "build",
      fallback: demo ? undefined : "index.html",
    }),
  },
};

export default config;
