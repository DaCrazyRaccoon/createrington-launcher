import { BACKUPS_HINT, BACKUPS_NAME, KEPT_HINT, KEPT_NAME } from "./backups";
import { searchQueryOf, SITE_LABELS } from "./contents";
import { SIZE_HINT } from "./gameWindow";
import { HOOK_ROWS, HOOK_VARIABLES, type Hook } from "./hooks";
import { CACHE_HINT } from "./troubleshooting";

export interface Setting {
  id: string;
  name: string;
  hint?: string;
  words: readonly string[];
}

interface SettingText {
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
      hint: "Instances, settings and playtime are shared by every account on this computer",
      words: ["sign out", "log out", "switch", "add", "Minecraft", "profile"],
    },
  }),
  game: settingsOf("game", {
    memory: {
      name: "Memory allocation",
      hint: "How much memory Minecraft may use",
      words: ["RAM", "heap", "Xmx", "gigabytes"],
    },
    java: {
      name: "Java runtime",
      hint: "Used by every instance that has no Java of its own",
      words: ["JDK", "JRE", "version", "path"],
    },
    flags: {
      name: "Java arguments",
      hint: "Used by every instance that has no arguments of its own",
      words: ["flags", "JVM", "options"],
    },
    environment: {
      name: "Environment variables",
      hint: "NAME=value pairs for every instance that has no variables of its own",
      words: ["env"],
    },
    reset: {
      name: "Reset Java settings",
      hint: "Back to the launcher's Java, no arguments and no variables",
      words: ["defaults", "Java"],
    },
    windowSize: {
      name: "Window size",
      hint: SIZE_HINT,
      words: ["resolution", "game window"],
    },
    fullscreen: {
      name: "Fullscreen",
      hint: "Start the game in fullscreen",
      words: ["screen", "game window"],
    },
    whilePlaying: {
      name: "When the game starts",
      hint: "What the launcher does while the game runs",
      words: ["minimise", "minimize", "close", "hide", "open"],
    },
    afterGame: {
      name: "When the game closes",
      hint: "Bring the launcher back when it was minimised",
      words: ["restore", "exit"],
    },
    backups: {
      name: BACKUPS_NAME,
      hint: BACKUPS_HINT,
      words: ["automatic", "saves", "zip"],
    },
    backupsKept: {
      name: KEPT_NAME,
      hint: KEPT_HINT,
      words: ["backups", "automatic", "saves", "count"],
    },
  }),
  hooks: settingsOf("hooks", {
    "pre-launch": hookText("pre-launch"),
    wrapper: hookText("wrapper"),
    "post-exit": hookText("post-exit"),
    variables: {
      name: "Variables",
      hint: "Commands run in the instance's folder, without a shell: a program and its arguments. They can use these variables, which they also get in their environment.",
      words: [...HOOK_VARIABLES.map(({ name }) => name), ...HOOK_WORDS],
    },
  }),
  content: settingsOf("content", {
    releases: {
      name: "Content updates",
      hint: "Which files count as a newer version of a mod, resource pack or shader",
      words: ["beta", "alpha", "release", "channel", "offered"],
    },
    onStart: {
      name: "Check for updates when an instance opens",
      hint: "Otherwise content updates are looked for on the Contents page only",
      words: ["startup", "automatic", "content updates", "launcher opens"],
    },
    site: {
      name: "Default source",
      hint: "Where Add content and Add instance open",
      words: [SITE_LABELS.curseforge, SITE_LABELS.modrinth, "site", "platform"],
    },
    createrington: {
      name: "Createrington",
      hint: "The Createrington tab when adding an instance",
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
      hint: "Colours of the launcher",
      words: ["dark", "light", "system", "colour", "color", "mode"],
    },
    scale: {
      name: "Interface scale",
      hint: "Size of text and controls in the launcher",
      words: ["zoom", "font", "UI"],
    },
    motion: {
      name: "Reduce motion",
      hint: "Animations and transitions in the launcher",
      words: ["animations", "accessibility"],
    },
    frame: {
      name: "System window frame",
      hint: "Use the title bar of Windows or Linux instead of the launcher's own",
      words: ["title bar", "decorations", "native"],
    },
  }),
  preferences: settingsOf("preferences", {
    startPage: {
      name: "Start page",
      hint: "What the launcher shows when it opens",
      words: ["startup", "home", "library", "last opened"],
    },
    launcherUpdates: {
      name: "Launcher updates",
      hint: "Install a new version when the launcher starts, or offer it in the sidebar",
      words: ["automatic", "self-update", "version"],
    },
    releaseNotes: {
      name: "Release notes",
      hint: "Open what changed after the launcher updates",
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
      hint: "Shown only for instances that have schematics",
      words: SIDEBAR_WORDS,
    },
  }),
  notifications: settingsOf("notifications", {
    desktop: {
      name: "Desktop notifications",
      hint: "Show notifications outside the launcher while it is minimised or in the background",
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
      hint: "Shows what you play on Discord",
      words: ["status", "activity"],
    },
    modpack: {
      name: "Show the instance on Discord",
      hint: "Its name and icon",
      words: ["Rich Presence", "modpack"],
    },
    server: {
      name: "Show the server on Discord",
      hint: "The address of the server the launcher started the game on",
      words: ["Rich Presence", "IP"],
    },
    curseforgeKey: {
      name: "CurseForge API key",
      hint: "Optional, to ask CurseForge directly",
      words: ["token"],
    },
  }),
  storage: settingsOf("storage", {
    usage: {
      name: "Usage",
      hint: "How much space instances, Minecraft, Java, logs and the cache take",
      words: ["disk", "size"],
    },
    parallelDownloads: {
      name: "Parallel downloads",
      hint: "How many files download at once",
      words: ["speed", "concurrent", "simultaneous"],
    },
    unused: {
      name: "Unused game files",
      hint: "Minecraft versions, mod loaders and Java runtimes no instance runs on anymore. An instance that needs one again downloads it",
      words: ["free up space", "clean", "remove"],
    },
    oldLogs: {
      name: "Old logs",
      hint: "The launcher's earlier logs and the game's archived logs inside each instance's folder. The latest ones stay",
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
      hint: "The launcher's own log files",
      words: ["logs", "open", "directory"],
    },
    dataFolder: {
      name: "Data folder",
      hint: "Everything the launcher keeps: instances, Java, settings and the cache",
      words: ["files", "location", "directory", "open"],
    },
    diagnostics: {
      name: "Diagnostic info",
      hint: "The launcher, this computer, every instance, the settings and the end of the logs, as one text to paste or save. Names and access tokens are masked",
      words: ["bug report", "copy", "save", "system", "diagnostics"],
    },
    verboseLogging: {
      name: "Verbose logging",
      hint: "Writes more detail to the launcher's log. Turn it on before reproducing a problem",
      words: ["debug", "logs", "detail", "bug report"],
    },
    launcherLog: {
      name: "Launcher log",
      hint: "Uploads the launcher's log to mclo.gs, where anyone with the link can read it",
      words: ["bug report", "share", "logs"],
    },
    reinstallJava: {
      name: "Reinstall Java",
      hint: "Removes the Java the launcher installed for itself. It is downloaded again the next time an instance starts or installs",
      words: ["runtime", "repair"],
    },
    reset: {
      name: "Reset all settings",
      hint: "Puts every setting back to its default. Each instance's own options, your accounts and your CurseForge key stay",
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
