import { beforeEach, vi } from "vitest";
import { invoke } from "@/lib/invoke";

export interface Asked {
  command: string;
  args: Record<string, unknown> | undefined;
  answer: (value?: unknown) => void;
  refuse: (error: unknown) => void;
}

export interface AskedInvoke {
  asked: Asked[];
  commands: () => string[];
  settled: () => Promise<void>;
}

export function askedInvoke(): AskedInvoke {
  const asked: Asked[] = [];
  beforeEach(() => {
    asked.length = 0;
    vi.mocked(invoke)
      .mockReset()
      .mockImplementation(
        (command: string, args?: Record<string, unknown>) =>
          new Promise((answer, refuse) => {
            asked.push({ command, args, answer, refuse });
          }),
      );
  });
  return {
    asked,
    commands: () => asked.map((call) => call.command),
    settled: () => new Promise((resolve) => setTimeout(resolve, 0)),
  };
}
