import { invoke as invokeCommand, isTauri } from "@tauri-apps/api/core";
import { isFailure } from "./failure";
import type { UiLevel } from "./generated/UiLevel";
import type { UiReport } from "./generated/UiReport";
import type { UiSource } from "./generated/UiSource";

export type { UiLevel, UiSource };

const REPEAT_QUIET_MS = 60_000;
const BUDGET_WINDOW_MS = 60_000;
const REPORTS_PER_WINDOW = 20;
const MAX_MESSAGE_CHARS = 8_000;
const CHUNK_FAILURES = [
  "Failed to fetch dynamically imported module",
  "error loading dynamically imported module",
  "Importing a module script failed",
  "Unable to preload CSS",
];

export class ReportGate {
  private readonly lastSent = new Map<string, number>();
  private sent: number[] = [];

  admits(key: string, now: number): boolean {
    for (const [seen, at] of this.lastSent) {
      if (now - at >= REPEAT_QUIET_MS) this.lastSent.delete(seen);
    }
    if (this.lastSent.has(key)) return false;
    this.sent = this.sent.filter((at) => now - at < BUDGET_WINDOW_MS);
    if (this.sent.length >= REPORTS_PER_WINDOW) return false;
    this.sent.push(now);
    this.lastSent.set(key, now);
    return true;
  }
}

const gate = new ReportGate();
const reported = new WeakSet<object>();

export function describeError(error: unknown): string {
  if (error instanceof Error) {
    const heading = `${error.name}: ${error.message}`;
    const stack = error.stack ?? "";
    if (stack.includes(heading)) return stack;
    return stack ? `${heading}\n${stack}` : heading;
  }
  if (isFailure(error)) return `${error.kind}: ${error.message}`;
  if (typeof error === "string") return error;
  try {
    return JSON.stringify(error) ?? String(error);
  } catch {
    return String(error);
  }
}

export function isChunkFailure(error: unknown): boolean {
  const text =
    error instanceof Error
      ? error.message
      : typeof error === "string"
        ? error
        : "";
  return CHUNK_FAILURES.some((failure) => text.includes(failure));
}

export function commandFailureText(command: string, error: unknown): string {
  const kind = isFailure(error) ? error.kind : describeError(error);
  return `${command} failed: ${kind}`;
}

function firstReport(error: unknown): boolean {
  if (typeof error !== "object" || error === null) return true;
  if (reported.has(error)) return false;
  reported.add(error);
  return true;
}

export function logFromUi(
  level: UiLevel,
  source: UiSource,
  message: string,
): void {
  if (!isTauri() || !gate.admits(`${source} ${message}`, Date.now())) return;
  const report: UiReport = {
    level,
    source,
    message: message.slice(0, MAX_MESSAGE_CHARS),
  };
  invokeCommand<void>("log_frontend", { report }).catch(() => undefined);
}

export function logError(
  level: UiLevel,
  source: UiSource,
  error: unknown,
  context = "",
): void {
  if (!firstReport(error)) return;
  const caught = isChunkFailure(error) ? "chunk" : source;
  logFromUi(level, caught, `${describeError(error)}${context}`);
}

export function logCommandFailure(command: string, error: unknown): void {
  firstReport(error);
  logFromUi("warn", "command", commandFailureText(command, error));
}

export function loadChunk<T>(load: () => Promise<T>): Promise<T> {
  return load().catch((error: unknown) => {
    logError("error", "chunk", error);
    throw error;
  });
}

export function logUncaught(target: Window = window): () => void {
  const onError = (event: ErrorEvent) => {
    const where = event.filename
      ? ` (${event.filename}:${event.lineno}:${event.colno})`
      : "";
    logError("error", "script", event.error ?? `${event.message}${where}`);
  };
  const onRejection = (event: PromiseRejectionEvent) => {
    logError("warn", "promise", event.reason);
  };
  target.addEventListener("error", onError);
  target.addEventListener("unhandledrejection", onRejection);
  return () => {
    target.removeEventListener("error", onError);
    target.removeEventListener("unhandledrejection", onRejection);
  };
}
