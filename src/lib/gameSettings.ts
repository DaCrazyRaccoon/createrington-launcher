import { SIZE_HINT } from "./gameWindow";
import type { SettingText } from "./settingsSearch";

export const GAME_SETTINGS = {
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
    name: "Back up worlds when the game closes",
    hint: "Zips every world you played into the instance's backups folder",
    words: ["automatic", "saves", "zip"],
  },
  backupsKept: {
    name: "Keep the last",
    hint: "Older automatic backups of a world are deleted",
    words: ["backups", "automatic", "saves", "count"],
  },
} satisfies Record<string, SettingText>;
