import type { InstallFailureKind } from "./install";
import { invokeFor } from "./instances";

export type CrashCause = "out-of-memory";

export interface GameExit {
  crashed: boolean;
  stopped: boolean;
  code: number | null;
  cause: CrashCause | null;
}

export type GameFailureKind =
  | InstallFailureKind
  | "already-running"
  | "signed-out"
  | "not-installed"
  | "folder"
  | "start"
  | "wait"
  | "settings"
  | "settings-unreadable"
  | "no-log"
  | "log-read"
  | "share-network"
  | "share-refused";

export interface GameFailure {
  kind: GameFailureKind;
  message: string;
}

export interface MemorySettings {
  launcherMb: number;
  customMb: number | null;
  minMb: number;
  maxMb: number;
  stepMb: number;
}

export interface Playtime {
  lastPlayedAt: number | null;
  playedSeconds: number;
}

export function startGame(
  instance: string,
  server: string | null = null,
): Promise<GameExit> {
  return invokeFor<GameExit>("game_start", instance, { server });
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
