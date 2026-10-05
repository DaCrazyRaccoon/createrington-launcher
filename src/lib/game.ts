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

export function startGame(): Promise<GameExit> {
  return invoke<GameExit>("game_start");
}

export function isGameRunning(): Promise<boolean> {
  return invoke<boolean>("game_status");
}

export function getMemory(): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_get");
}

export function setLauncherMemory(memoryMb: number): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_set_launcher", { memoryMb });
}

export function setCustomMemory(
  memoryMb: number | null,
): Promise<MemorySettings> {
  return invoke<MemorySettings>("memory_set_custom", { memoryMb });
}
