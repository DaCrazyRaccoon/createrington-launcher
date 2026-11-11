import { act } from "@testing-library/react";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { Failure } from "@/lib/failure";

export type Args = Record<string, unknown>;
export type Commands = Record<string, unknown>;

export interface Backend {
  unanswered: string[];
  answer: (command: string, answer: unknown) => void;
  argsOf: (command: string) => Args[];
  emit: (event: string, payload: unknown) => Promise<void>;
}

export interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
}

const WINDOW: Commands = {
  log_frontend: null,
  "plugin:window|is_maximized": false,
};

let unanswered: string[] = [];

export function fails(failure: Failure): () => Promise<never> {
  return () => Promise.reject(failure);
}

export function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => undefined;
  let reject: (error: unknown) => void = () => undefined;
  const promise = new Promise<T>((done, failed) => {
    resolve = done;
    reject = failed;
  });
  return { promise, resolve, reject };
}

export function mockBackend(commands: Commands = {}): Backend {
  const table = new Map(Object.entries({ ...WINDOW, ...commands }));
  const calls: { command: string; args: Args }[] = [];
  unanswered = [];
  mockIPC(
    (command, payload) => {
      const args = (payload ?? {}) as Args;
      calls.push({ command, args });
      if (!table.has(command)) {
        unanswered.push(command);
        return Promise.reject({
          kind: "unmocked",
          message: `No answer for ${command}`,
        });
      }
      const answer = table.get(command);
      return typeof answer === "function" ? answer(args) : answer;
    },
    { shouldMockEvents: true },
  );
  mockWindows("main");
  return {
    unanswered,
    answer: (command, answer) => table.set(command, answer),
    argsOf: (command) =>
      calls.filter((call) => call.command === command).map((call) => call.args),
    emit: (event, payload) => act(() => emit(event, payload)),
  };
}

export function resetBackend(): string[] {
  const left = unanswered;
  unanswered = [];
  clearMocks();
  return left;
}
