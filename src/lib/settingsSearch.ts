import { searchQueryOf, SITE_LABELS } from "./contents";
import { GAME_SETTINGS } from "./gameSettings";
import { HOOK_ROWS, HOOK_VARIABLES, type Hook } from "./hooks";
import { CACHE_HINT } from "./troubleshooting";

export interface Setting {
  id: string;
  name: string;
  hint?: string;
  words: readonly string[];
}

export interface SettingText {
  name: string;
  hint?: string;
  words?: readonly string[];
}

function settingsOf<K extends string>(
  section: string,
  texts: Record<K, SettingText>,
): Record<K, Setting> {
  const settings = {} as Record<K, Setting>;
  for (const key in texts) {
    const { name, hint, words = [] } = texts[key];
    settings[key] = { id: `${section}.${key}`, name, hint, words };
  }
  return settings;
}

const HOOK_WORDS = ["script", "command", "launch"];
const SIDEBAR_WORDS = ["sidebar", "hide", "show", "page"];
const NOTICE_WORDS = ["notification", "notice", "toast"];
const SOURCE_WORDS = ["sources", "hide", "show", "tab"];

function hookText(hook: Hook): SettingText {
  const row = HOOK_ROWS.find((each) => each.hook === hook);
  return { name: row?.name ?? hook, hint: row?.hint, words: HOOK_WORDS };
}

export const SETTINGS = {
  account: settingsOf("account", {
    accounts: {
      name: "Microsoft accounts",
      hint: "All accounts share instances, settings and playtime",
      words: ["sign out", "log out", "switch", "add", "Minecraft", "profile"],
    },
  }),
  game: settingsOf("game", GAME_SETTINGS),
  hooks: settingsOf("hooks", {
    "pre-launch": hookText("pre-launch"),
    wrapper: hookText("wrapper"),
    "post-exit": hookText("post-exit"),
    variables: {
      name: "Variables",
      hint: "Commands run in the instance folder, without a shell. These variables work in the command and in its environment.",
      words: [...HOOK_VARIABLES.map(({ name }) => name), ...HOOK_WORDS],
    },
  }),
  content: settingsOf("content", {
    releases: {
      name: "Content updates",
      hint: "Release types offered as updates",
      words: ["beta", "alpha", "release", "channel", "offered"],
    },
    onStart: {
      name: "Check for updates when an instance opens",
      hint: "When off, updates are checked on the Content page only",
      words: ["startup", "automatic", "content updates", "launcher opens"],
    },
    site: {
      name: "Default source",
      hint: "Opened first in Add content and Add instance",
      words: [SITE_LABELS.curseforge, SITE_LABELS.modrinth, "site", "platform"],
    },
    createrington: {
      name: "Createrington",
      hint: "Createrington tab in Add instance",
      words: ["modpacks", ...SOURCE_WORDS],
    },
    curseforge: {
      name: SITE_LABELS.curseforge,
      hint: "Mods, resource packs, shaders and modpacks from CurseForge",
      words: SOURCE_WORDS,
    },
    modrinth: {
      name: SITE_LABELS.modrinth,
      hint: "Mods, resource packs, shaders and modpacks from Modrinth",
      words: SOURCE_WORDS,
    },
  }),
  appearance: settingsOf("appearance", {
    theme: {
      name: "Theme",
      hint: "Launcher colors",
      words: ["dark", "light", "system", "colour", "color", "mode"],
    },
    scale: {
      name: "Interface scale",
      hint: "Size of text and controls",
      words: ["zoom", "font", "UI"],
    },
    motion: {
      name: "Reduce motion",
      hint: "Fewer animations and transitions",
      words: ["animations", "accessibility"],
    },
    frame: {
      name: "System window frame",
      hint: "Use the title bar of the system",
      words: ["title bar", "decorations", "native", "Windows", "Linux"],
    },
  }),
  preferences: settingsOf("preferences", {
    startPage: {
      name: "Start page",
      hint: "Page shown when the launcher opens",
      words: ["startup", "home", "library", "last opened"],
    },
    launcherUpdates: {
      name: "Launcher updates",
      hint: "Install updates automatically or ask first",
      words: ["automatic", "self-update", "version"],
    },
    releaseNotes: {
      name: "Release notes",
      hint: "Show what changed after an update",
      words: ["changelog", "what's new"],
    },
    servers: {
      name: "Servers",
      hint: "Your servers and who is online",
      words: SIDEBAR_WORDS,
    },
    saves: {
      name: "Saves",
      hint: "Worlds and backups of the open instance",
      words: SIDEBAR_WORDS,
    },
    screenshots: {
      name: "Screenshots",
      hint: "Screenshots and videos of the open instance",
      words: SIDEBAR_WORDS,
    },
    schematics: {
      name: "Schematics",
      hint: "Only for instances with schematics",
      words: SIDEBAR_WORDS,
    },
  }),
  notifications: settingsOf("notifications", {
    desktop: {
      name: "Desktop notifications",
      hint: "Shown while the launcher is minimized or in the background",
      words: ["system", "toast"],
    },
    finished: {
      name: "Finished installs",
      hint: "When an install, update or repair finishes",
      words: NOTICE_WORDS,
    },
    failures: {
      name: "Failed installs",
      hint: "When an install, update or repair fails while the launcher is in the background",
      words: ["errors", ...NOTICE_WORDS],
    },
    updates: {
      name: "Updates available",
      hint: "When the launcher, an instance or its content has a newer version",
      words: NOTICE_WORDS,
    },
    crashes: {
      name: "Game crashes",
      hint: "When the game crashes while the launcher is in the background",
      words: NOTICE_WORDS,
    },
  }),
  integrations: settingsOf("integrations", {
    presence: {
      name: "Rich Presence",
      hint: "Show what you play on Discord",
      words: ["status", "activity"],
    },
    modpack: {
      name: "Show instance on Discord",
      hint: "Instance name and icon",
      words: ["Rich Presence", "modpack"],
    },
    server: {
      name: "Show server on Discord",
      hint: "Address of the server you join from the launcher",
      words: ["Rich Presence", "IP"],
    },
    curseforgeKey: {
      name: "CurseForge API key",
      hint: "Optional, for direct access to CurseForge",
      words: ["token"],
    },
  }),
  storage: settingsOf("storage", {
    usage: {
      name: "Usage",
      hint: "Space used by instances, Minecraft, Java, logs and the cache",
      words: ["disk", "size"],
    },
    parallelDownloads: {
      name: "Parallel downloads",
      hint: "Files downloaded at once",
      words: ["speed", "concurrent", "simultaneous"],
    },
    unused: {
      name: "Unused game files",
      hint: "Minecraft versions, loaders and Java runtimes no instance uses. Downloaded again when needed",
      words: ["free up space", "clean", "remove"],
    },
    oldLogs: {
      name: "Old logs",
      hint: "Earlier launcher logs and archived game logs. The latest are kept",
      words: ["free up space", "clean", "delete"],
    },
    cache: {
      name: "Cache",
      hint: CACHE_HINT,
      words: ["free up space", "clear", "clean"],
    },
  }),
  troubleshooting: settingsOf("troubleshooting", {
    logFolder: {
      name: "Log folder",
      hint: "Launcher log files",
      words: ["logs", "open", "directory"],
    },
    dataFolder: {
      name: "Data folder",
      hint: "Instances, Java, settings and the cache",
      words: ["files", "location", "directory", "open"],
    },
    diagnostics: {
      name: "Diagnostic info",
      hint: "Launcher, system, instance and log details",
      words: ["bug report", "copy", "save", "system", "diagnostics"],
    },
    verboseLogging: {
      name: "Verbose logging",
      hint: "More detail in the launcher log",
      words: ["debug", "logs", "detail", "bug report"],
    },
    launcherLog: {
      name: "Launcher log",
      hint: "Uploads the launcher log to mclo.gs, where anyone with the link can read it",
      words: ["bug report", "share", "logs"],
    },
    reinstallJava: {
      name: "Reinstall Java",
      hint: "Removes the Java installed by the launcher. Downloaded again when needed",
      words: ["runtime", "repair"],
    },
    reset: {
      name: "Reset all settings",
      hint: "Restores all defaults. Instance options, accounts and the CurseForge key are kept",
      words: ["defaults", "factory"],
    },
  }),
};

export type SettingsSection = keyof typeof SETTINGS;

export interface SearchedSection {
  id: SettingsSection;
  label: string;
}

export interface SettingsFound<S extends SearchedSection> {
  section: S;
  settings: Setting[];
}

const WORD_BREAK = /[^\p{L}\p{N}]+/u;

function wordsOf(text: string): string[] {
  return text.toLowerCase().split(WORD_BREAK).filter(Boolean);
}

function holds(own: string[], query: string[]): boolean {
  return query.every((word) => own.some((each) => each.startsWith(word)));
}

export function searchesSettings(text: string): boolean {
  return searchQueryOf(text) !== "";
}

export function searchSettings<S extends SearchedSection>(
  sections: readonly S[],
  text: string,
): SettingsFound<S>[] {
  const query = wordsOf(searchQueryOf(text));
  if (query.length === 0) return [];
  return sections
    .map((section) => ({
      section,
      settings: Object.values<Setting>(SETTINGS[section.id]).filter(
        ({ name, hint, words }) =>
          holds(
            wordsOf([section.label, name, hint ?? "", ...words].join(" ")),
            query,
          ),
      ),
    }))
    .filter(({ settings }) => settings.length > 0);
}
