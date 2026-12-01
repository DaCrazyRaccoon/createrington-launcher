import { SIZE_HINT } from "./gameWindow";
import type { SettingText } from "./settingsSearch";

// Apart from SETTINGS because Options reads these: SETTINGS would pull the whole search
// table into the entry chunk.
export const GAME_SETTINGS = {
  memory: {
    name: "Memory allocation",
    hint: "How much memory Minecraft may use",
    words: ["RAM", "heap", "Xmx", "gigabytes"],
  },
  java: {
    name: "Java runtime",
    hint: "Java used to run the game",
    words: ["JDK", "JRE", "version", "path"],
  },
  flags: {
    name: "Java arguments",
    hint: "Added after the launcher's own arguments",
    words: ["flags", "JVM", "options"],
  },
  environment: {
    name: "Environment variables",
    hint: "NAME=value pairs set for the game",
    words: ["env"],
  },
  reset: {
    name: "Reset Java settings",
    hint: "Restores the default Java, arguments and variables",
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
    hint: "What the launcher does while you play",
    words: ["minimise", "minimize", "close", "hide", "open"],
  },
  afterGame: {
    name: "When the game closes",
    hint: "Restore the minimized launcher",
    words: ["restore", "exit"],
  },
  backups: {
    name: "Back up worlds when the game closes",
    hint: "Zips every world you played into the backups folder",
    words: ["automatic", "saves", "zip"],
  },
  backupsKept: {
    name: "Keep the last",
    hint: "Older automatic backups of a world are deleted",
    words: ["backups", "automatic", "saves", "count"],
  },
} satisfies Record<string, SettingText>;
