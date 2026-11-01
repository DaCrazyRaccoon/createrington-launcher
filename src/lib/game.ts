import type { GameExit } from "./generated/GameExit";
import type { MemorySettings } from "./generated/MemorySettings";
import type { Playtime } from "./generated/Playtime";
import { invokeFor } from "./instances";

export type { CrashCause } from "./generated/CrashCause";
export type { GameFailure } from "./generated/GameFailure";
export type { GameExit, MemorySettings, Playtime };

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

export function stopGame(instance: string): Promise<boolean> {
  return invokeFor<boolean>("game_stop", instance);
}

export function getPlaytime(instance: string): Promise<Playtime> {
  return invokeFor<Playtime>("game_playtime", instance);
}

export function getMemory(instance: string): Promise<MemorySettings> {
  return invokeFor<MemorySettings>("memory_get", instance);
}

export function setLauncherMemory(
  instance: string,
  memoryMb: number,
): Promise<MemorySettings> {
  return invokeFor<MemorySettings>("memory_set_launcher", instance, {
    memoryMb,
  });
}

export function setCustomMemory(
  instance: string,
  memoryMb: number | null,
): Promise<MemorySettings> {
  return invokeFor<MemorySettings>("memory_set_custom", instance, {
    memoryMb,
  });
}

export function getContentManagement(instance: string): Promise<boolean> {
  return invokeFor<boolean>("content_management_get", instance);
}

export function setContentManagement(
  instance: string,
  on: boolean,
): Promise<boolean> {
  return invokeFor<boolean>("content_management_set", instance, { on });
}
