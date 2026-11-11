import { follow } from "./events";
import type { GameExit } from "./generated/GameExit";
import type { MemorySettings } from "./generated/MemorySettings";
import type { Playtime } from "./generated/Playtime";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type { CrashCause } from "./generated/CrashCause";
export type { GameFailure } from "./generated/GameFailure";
export type { GameExit, MemorySettings, Playtime };

const GAME_RUNNING_EVENT = "game-running";

export function startGame(
  instance: string,
  server: string | null = null,
  world: string | null = null,
  quiet = false,
): Promise<GameExit> {
  return invokeFor<GameExit>("game_start", instance, { server, world, quiet });
}

export function isGameRunning(instance: string): Promise<boolean> {
  return invokeFor<boolean>("game_status", instance);
}

export function getRunningGame(): Promise<string | null> {
  return invoke<string | null>("game_running");
}

export function onRunningGame(
  listener: (instance: string | null) => void,
): () => void {
  return follow<string | null>(GAME_RUNNING_EVENT, getRunningGame, listener);
}

export function stopGame(instance: string): Promise<boolean> {
  return invokeFor<boolean>("game_stop", instance);
}

export function getPlaytime(instance: string): Promise<Playtime> {
  return invokeFor<Playtime>("game_playtime", instance);
}
