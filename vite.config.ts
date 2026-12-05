import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { lingui } from "@lingui/vite-plugin";
import path from "node:path";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;
// The translate window is in every build but the one players get.
const translate = process.env.LAUNCHER_CHANNEL !== "production";
const TRANSLATE_WINDOW = "translate-window";

const launcher = {
  rolldownOptions: {
    output: {
      // In the entry the catalogue costs 47 kB of its budget. As a chunk
      // of its own the page preloads it next to the entry.
      codeSplitting: {
        groups: [{ name: "english", test: /locales.en[.]po/ }],
      },
    },
  },
};

// Built in a pass of its own (scripts/build-translate-window.mjs): as a second
// page of one build it shares chunks with the launcher's page, which then
// starts from other files in a staging build than in a production one.
const translateWindow = {
  emptyOutDir: false,
  assetsDir: "assets/translate",
  rolldownOptions: {
    input: path.resolve(import.meta.dirname, "translate.html"),
  },
};

export default defineConfig(({ mode }) => ({
  plugins: [lingui({ macroTransform: true }), react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  define: { __TRANSLATE__: JSON.stringify(translate) },
  build: mode === TRANSLATE_WINDOW ? translateWindow : launcher,
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
}));
