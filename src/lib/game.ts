import { invoke } from "@tauri-apps/api/core";
import type { InstallFailureKind } from "./install";

export type CrashCause = "out-of-memory";

export interface GameExit {
  crashed: boolean;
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

export function startGame(instance: string): Promise<GameExit> {
  return invoke<GameExit>("game_start", { instance });
}

export function isGameRunning(instance: string): Promise<boolean> {
  return invoke<boolean>("game_status", { instance });
}

export function getMemory(instance: string): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_get", { instance });
}

export function setLauncherMemory(
  instance: string,
  memoryMb: number,
): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_set_launcher", { instance, memoryMb });
}

export function setCustomMemory(
  instance: string,
  memoryMb: number | null,
): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_set_custom", { instance, memoryMb });
}
