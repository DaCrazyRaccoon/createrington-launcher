import { invoke } from "@tauri-apps/api/core";
import type { InstallFailureKind } from "./install";

export interface GameExit {
  crashed: boolean;
  code: number | null;
}

export type GameFailureKind =
  | InstallFailureKind
  | "already-running"
  | "signed-out"
  | "not-installed"
  | "folder"
  | "start"
  | "wait"
  | "settings";

export interface GameFailure {
  kind: GameFailureKind;
  message: string;
}

export interface MemorySetting {
  memoryMb: number;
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

export function getMemory(): Promise<MemorySetting> {
  return invoke<MemorySetting>("memory_get");
}

export function setMemory(memoryMb: number): Promise<MemorySetting> {
  return invoke<MemorySetting>("memory_set", { memoryMb });
}
