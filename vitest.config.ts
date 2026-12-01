import { availableParallelism } from "node:os";
import path from "node:path";
import { lingui } from "@lingui/vite-plugin";
import { defineConfig } from "vitest/config";

// More workers do not shorten the suite and make its heaviest tests time out.
const MOST_WORKERS = 10;
const DOM_TEST_TIMEOUT_MS = 15_000;

const WITH_DOM = [
  "src/*.test.{ts,tsx}",
  "src/!(lib)/**/*.test.{ts,tsx}",
  "src/lib/browserGuard.test.ts",
  "src/lib/cutOff.test.ts",
  "src/lib/frame.test.ts",
  "src/lib/keyboardFocus.test.ts",
  "src/lib/language.test.ts",
  "src/lib/keptPictures.test.ts",
  "src/lib/rich-text/**/*.test.ts",
  "src/lib/rowOpening.test.ts",
  "src/lib/titleBar.test.ts",
  "src/lib/viewerKeys.test.ts",
  "src/lib/window.test.ts",
];

export default defineConfig({
  plugins: [lingui({ macroTransform: true })],
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  test: {
    setupFiles: ["src/test/language.ts"],
    maxWorkers: Math.max(1, Math.min(MOST_WORKERS, availableParallelism() - 1)),
    projects: [
      {
        extends: true,
        test: {
          name: "dom",
          environment: "jsdom",
          include: WITH_DOM,
          testTimeout: DOM_TEST_TIMEOUT_MS,
        },
      },
      {
        extends: true,
        test: {
          name: "logic",
          environment: "node",
          include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.mjs"],
          exclude: WITH_DOM,
        },
      },
    ],
  },
});
