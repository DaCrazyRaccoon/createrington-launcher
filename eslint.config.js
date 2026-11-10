import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import tseslint from "typescript-eslint";
import prettierPlugin from "eslint-plugin-prettier/recommended";
import { defineConfig, globalIgnores } from "eslint/config";
import noComments from "./eslint/no-comments.js";
import noRawColours from "./eslint/no-raw-colours.js";

// The only raw colours the launcher draws on purpose. Everything else comes
// from a theme token.
const RAW_COLOURS_ALLOWED = [
  { match: "#f16436", why: "CurseForge's brand colour" },
  { match: "#1bd96a", why: "Modrinth's brand colour" },
  {
    match: "^shadow-black/\\d+$|rgb\\(0[ _]0[ _]0/",
    why: "a shadow stays black in both themes",
  },
  {
    match: "red-600|-white$",
    in: "src/components/title-bar.tsx",
    why: "the window close button turns red like the OS's",
  },
];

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
  {
    // The two homes of TanStack Virtual. The rule only says the React Compiler
    // would skip them, and the launcher does not run the compiler.
    files: ["src/hooks/use-virtual-rows.ts", "src/components/ui/tile-grid.tsx"],
    rules: {
      "react-hooks/incompatible-library": "off",
    },
  },
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: {
      launcher: {
        rules: { "no-raw-colours": noRawColours, "no-comments": noComments },
      },
    },
    rules: {
      "launcher/no-raw-colours": ["error", { allow: RAW_COLOURS_ALLOWED }],
      "launcher/no-comments": "error",
    },
  },
  {
    files: ["src/lib/generated/**"],
    rules: {
      "launcher/no-comments": "off",
    },
  },
]);
