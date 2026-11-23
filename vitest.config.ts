import path from "node:path";
import { defineConfig } from "vitest/config";

const WITH_DOM = [
  "src/*.test.{ts,tsx}",
  "src/!(lib)/**/*.test.{ts,tsx}",
  "src/lib/browserGuard.test.ts",
  "src/lib/keyboardFocus.test.ts",
  "src/lib/keptPictures.test.ts",
  "src/lib/richText/**/*.test.ts",
  "src/lib/toasts.test.ts",
  "src/lib/viewerKeys.test.ts",
];

export default defineConfig({
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  test: {
    projects: [
      {
        extends: true,
        test: { name: "dom", environment: "jsdom", include: WITH_DOM },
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
