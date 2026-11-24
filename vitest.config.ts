import { availableParallelism } from "node:os";
import path from "node:path";
import { defineConfig } from "vitest/config";

// Past ten workers the suite gets no faster and its heaviest tests start to
// time out: measured in #665 on 20 threads (3 workers 149 s, 5 108 s, 10 99 s,
// 20 95 s with timeouts).
const MOST_WORKERS = 10;

// A test that clicks through a whole dialog takes one to three seconds alone
// and several times that while every worker is busy.
const DOM_TEST_TIMEOUT_MS = 15_000;

const WITH_DOM = [
  "src/*.test.{ts,tsx}",
  "src/!(lib)/**/*.test.{ts,tsx}",
  "src/lib/browserGuard.test.ts",
  "src/lib/cutOff.test.ts",
  "src/lib/frame.test.ts",
  "src/lib/keyboardFocus.test.ts",
  "src/lib/keptPictures.test.ts",
  "src/lib/rich-text/**/*.test.ts",
  "src/lib/rowOpening.test.ts",
  "src/lib/titleBar.test.ts",
  "src/lib/viewerKeys.test.ts",
];

export default defineConfig({
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  test: {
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
          include: ["src/**/*.test.{ts,tsx}"],
          exclude: WITH_DOM,
        },
      },
    ],
  },
});
