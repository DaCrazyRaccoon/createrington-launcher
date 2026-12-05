import { msg } from "@lingui/core/macro";
import { SIZE_HINT } from "./game-window";
import type { SettingText } from "./settings-search";

// Apart from SETTINGS because Options reads these: SETTINGS would pull the whole search
// table into the entry chunk.
export const GAME_SETTINGS = {
  memory: {
    name: msg`Memory allocation`,
    hint: msg`How much memory Minecraft may use`,
    words: ["RAM", "heap", "Xmx", "gigabytes"],
  },
  java: {
    name: msg`Java runtime`,
    hint: msg`Java used to run the game`,
    words: ["JDK", "JRE", "version", "path"],
  },
  flags: {
    name: msg`Java arguments`,
    hint: msg`Added after the launcher's own arguments`,
    words: ["flags", "JVM", "options"],
  },
  environment: {
    name: msg`Environment variables`,
    hint: msg`NAME=value pairs set for the game`,
    words: ["env"],
  },
  reset: {
    name: msg`Reset Java settings`,
    hint: msg`Restores the default Java, arguments and variables`,
    words: ["defaults", "Java"],
  },
  windowSize: {
    name: msg`Window size`,
    hint: SIZE_HINT,
    words: ["resolution", "game window"],
  },
  fullscreen: {
    name: msg`Fullscreen`,
    hint: msg`Start the game in fullscreen`,
    words: ["screen", "game window"],
  },
  whilePlaying: {
    name: msg`When the game starts`,
    hint: msg`What the launcher does while you play`,
    words: ["minimise", "minimize", "close", "hide", "open"],
  },
  afterGame: {
    name: msg`When the game closes`,
    hint: msg`Restore the minimized launcher`,
    words: ["restore", "exit"],
  },
  backups: {
    name: msg`Back up worlds when the game closes`,
    hint: msg`Zips every world you played into the backups folder`,
    words: ["automatic", "saves", "zip"],
  },
  backupsKept: {
    name: msg`Keep the last`,
    hint: msg`Older automatic backups of a world are deleted`,
    words: ["backups", "automatic", "saves", "count"],
  },
} satisfies Record<string, SettingText>;
