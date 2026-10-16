import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import tseslint from "typescript-eslint";
import prettierPlugin from "eslint-plugin-prettier/recommended";
import { defineConfig, globalIgnores } from "eslint/config";

export default defineConfig([
  globalIgnores(["dist", "target", "src-tauri", ".pnpm-store", ".local"]),
  {
    files: ["**/*.{ts,tsx}"],
    extends: [
      js.configs.recommended,
      tseslint.configs.recommended,
      reactHooks.configs.flat.recommended,
      reactRefresh.configs.vite,
      prettierPlugin,
    ],
    languageOptions: {
      ecmaVersion: 2020,
      globals: globals.browser,
      parserOptions: {
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [
            {
              name: "@createrington/ui",
              importNames: [
                "DialogContent",
                "AlertDialogContent",
                "SheetContent",
              ],
              message:
                "Import it from components/ui/dialog: a dialog takes the focus itself when it opens, never its close button.",
            },
          ],
        },
      ],
    },
  },
  {
    files: ["src/components/ui/dialog.tsx"],
    rules: {
      "no-restricted-imports": "off",
    },
  },
]);
