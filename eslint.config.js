import { readdirSync } from "node:fs";
import js from "@eslint/js";
import { builtinRules } from "eslint/use-at-your-own-risk";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import tseslint from "typescript-eslint";
import prettierPlugin from "eslint-plugin-prettier/recommended";
import { defineConfig, globalIgnores } from "eslint/config";
import kebabCaseFileNames from "./eslint/kebab-case-file-names.js";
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
    match: "^#[0-9a-f]{6}$",
    in: "src/lib/skin-model/paint.ts",
    why: "the greys a new skin starts with are pixels of a skin, not a colour of the window",
  },
  {
    match: "^#[0-9a-f]{6}$",
    in: "src/pages/skins/hooks/use-skin-editor.ts",
    why: "the colour the pencil starts with is paint for a skin",
  },
  {
    match: "red-600|-white$",
    in: "src/components/title-bar/title-bar.tsx",
    why: "the window close button turns red like the OS's",
  },
];

const OTHER_FILE_NAMES_ALLOWED = [
  {
    files: ["src/lib/generated/**"],
    why: "a generated file is named after its Rust type",
  },
];

// Each import rule is ESLint's no-restricted-imports under its own name, so a
// file can be let off one rule without restating the others.
const restrictedImports = builtinRules.get("no-restricted-imports");
const IMPORT_RULES = [
  "tauri-only-in-lib",
  "invoke-through-wrapper",
  "lib-imports-no-ui",
  "page-imports-own-folder",
];

// Where a raw Tauri invoke is the point.
const RAW_INVOKE_ALLOWED = [
  {
    files: ["src/lib/invoke.ts"],
    why: "the wrapper every other command goes through",
  },
  { files: ["src/lib/ui-log.ts"], why: "a failure to log is not logged again" },
];

// src/components and src/hooks are what pages and screens share, so they import
// neither. This one is typescript-eslint's rule, which can let a type through.
const typedRestrictedImports = tseslint.plugin.rules["no-restricted-imports"];
const SHARED_IMPORTS_NO_PAGE = {
  regex: "^(@/|(\\.\\./)+)(pages|screens)(/|$)",
  message:
    "src/components and src/hooks import no page and no screen: what only one of them uses lives in its folder.",
};

// Where a shared file names the types of a page, and nothing but types.
const PAGE_TYPES_ALLOWED = [
  {
    files: ["src/hooks/use-instance.ts"],
    why: "the context MainScreen fills for its pages names what their hooks answer",
  },
];

const NATIVE_TITLE = {
  selector:
    "JSXOpeningElement[name.type='JSXIdentifier'][name.name=/^[a-z]/] > JSXAttribute[name.name='title']",
  message:
    "A tooltip goes through Hint (src/components/ui/hint.tsx), never a native title.",
};

const CLASS_NAME_ASSERTS = [
  "CallExpression[callee.property.name='toHaveClass']",
  "MemberExpression[property.name=/^(className|classList)$/]",
].map((selector) => ({
  selector,
  message: "A test asserts on roles and text, never on class names.",
}));

const SECTIONS = "src/pages/modpack";
const folders = (path) =>
  readdirSync(`${import.meta.dirname}/${path}`, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .filter((name) => name !== "components" && name !== "hooks");
const sections = folders(SECTIONS);

// A page, and each section of the modpack page, imports only its own
// components/ and hooks/; a section may also use the modpack page's.
const pageOwnsItsFolder = [
  ...folders("src/pages"),
  ...sections.map((name) => `modpack/${name}`),
].map((page) => ({
  files: [`src/pages/${page}/**/*.{ts,tsx}`],
  ignores:
    page === "modpack" ? sections.map((name) => `${SECTIONS}/${name}/**`) : [],
  rules: {
    "launcher/page-imports-own-folder": [
      "error",
      {
        patterns: [
          {
            group: [
              "@/pages/**/components/**",
              "@/pages/**/hooks/**",
              `!@/pages/${page}/components/**`,
              `!@/pages/${page}/hooks/**`,
              ...(page.startsWith("modpack/")
                ? [
                    "!@/pages/modpack/components/**",
                    "!@/pages/modpack/hooks/**",
                  ]
                : []),
            ],
            message:
              "A page imports no other page's components or hooks: move what two pages share to src/components or src/hooks.",
          },
        ],
      },
    ],
  },
}));

export default defineConfig([
  globalIgnores(["dist", "target", "src-tauri", ".*/"]),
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
            {
              name: "@createrington/ui",
              importNames: ["Tabs", "Select"],
              message:
                "Import it from components/ui/tabs or components/ui/select: the wrapper types the value, so onValueChange needs no cast.",
            },
          ],
        },
      ],
    },
  },
  {
    files: [
      "src/components/ui/dialog.tsx",
      "src/components/ui/tabs.tsx",
      "src/components/ui/select.tsx",
      "packages/translate/src/window/picker.tsx",
      "packages/translate/src/window/saved-dialog.tsx",
      "packages/translate/src/window/tabs.tsx",
    ],
    rules: {
      "no-restricted-imports": "off",
    },
  },
  {
    // The homes of TanStack Virtual. The rule only says the React Compiler
    // would skip them, and the launcher does not run the compiler.
    files: [
      "src/components/ui/use-virtual-rows.ts",
      "src/components/ui/tile-grid.tsx",
      "packages/translate/src/window/all-texts.tsx",
    ],
    rules: {
      "react-hooks/incompatible-library": "off",
    },
  },
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: {
      launcher: {
        rules: {
          "kebab-case-file-names": kebabCaseFileNames,
          "no-raw-colours": noRawColours,
          ...Object.fromEntries(
            IMPORT_RULES.map((name) => [name, restrictedImports]),
          ),
          "shared-imports-no-page": typedRestrictedImports,
        },
      },
    },
    rules: {
      "launcher/kebab-case-file-names": "error",
      "launcher/no-raw-colours": ["error", { allow: RAW_COLOURS_ALLOWED }],
      "launcher/tauri-only-in-lib": [
        "error",
        {
          patterns: [
            {
              group: ["@tauri-apps/*"],
              message:
                "Only src/lib talks to Tauri: add a typed wrapper there and import that.",
            },
          ],
        },
      ],
      "no-restricted-globals": [
        "error",
        {
          name: "fetch",
          message:
            "The window never calls the network: Rust does, through a command.",
        },
      ],
      "no-restricted-syntax": ["error", NATIVE_TITLE],
    },
  },
  {
    files: ["src/lib/**/*.{ts,tsx}", "src/test/**", "src/**/*.test.{ts,tsx}"],
    rules: {
      "launcher/tauri-only-in-lib": "off",
    },
  },
  {
    files: ["src/lib/**/*.{ts,tsx}"],
    ignores: ["src/lib/**/*.test.{ts,tsx}"],
    rules: {
      "launcher/invoke-through-wrapper": [
        "error",
        {
          paths: [
            {
              name: "@tauri-apps/api/core",
              importNames: ["invoke"],
              message:
                "Call commands through invoke from @/lib/invoke, which logs the failure and reports a required update.",
            },
          ],
        },
      ],
      "launcher/lib-imports-no-ui": [
        "error",
        {
          patterns: [
            {
              regex: "^(@/|(\\.\\./)+)(components|hooks|pages|screens)(/|$)",
              message:
                "src/lib sits below the interface: it imports no component, hook, page or screen.",
            },
          ],
        },
      ],
    },
  },
  ...pageOwnsItsFolder,
  {
    files: ["src/components/**/*.{ts,tsx}", "src/hooks/**/*.{ts,tsx}"],
    rules: {
      "launcher/shared-imports-no-page": [
        "error",
        { patterns: [SHARED_IMPORTS_NO_PAGE] },
      ],
    },
  },
  ...PAGE_TYPES_ALLOWED.map(({ files }) => ({
    files,
    rules: {
      "launcher/shared-imports-no-page": [
        "error",
        { patterns: [{ ...SHARED_IMPORTS_NO_PAGE, allowTypeImports: true }] },
      ],
    },
  })),
  {
    files: ["src/**/*.test.{ts,tsx}"],
    rules: {
      "no-restricted-syntax": ["error", NATIVE_TITLE, ...CLASS_NAME_ASSERTS],
    },
  },
  ...RAW_INVOKE_ALLOWED.map(({ files }) => ({
    files,
    rules: { "launcher/invoke-through-wrapper": "off" },
  })),
  ...OTHER_FILE_NAMES_ALLOWED.map(({ files }) => ({
    files,
    rules: { "launcher/kebab-case-file-names": "off" },
  })),
]);
