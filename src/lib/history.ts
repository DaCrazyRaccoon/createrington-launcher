export interface History<T> {
  entries: T[];
  index: number;
}

export function startedAt<T>(first: T): History<T> {
  return { entries: [first], index: 0 };
}

export function current<T>(history: History<T>): T {
  return history.entries[history.index];
}

export function visited<T>(
  history: History<T>,
  entry: T,
  same: (one: T, other: T) => boolean = Object.is,
): History<T> {
  if (same(current(history), entry)) return history;
  return {
    entries: [...history.entries.slice(0, history.index + 1), entry],
    index: history.index + 1,
  };
}

export function canGoBack<T>(history: History<T>): boolean {
  return history.index > 0;
}

export function canGoForward<T>(history: History<T>): boolean {
  return history.index < history.entries.length - 1;
}

export function wentBack<T>(history: History<T>): History<T> {
  return canGoBack(history)
    ? { ...history, index: history.index - 1 }
    : history;
}

export function wentForward<T>(history: History<T>): History<T> {
  return canGoForward(history)
    ? { ...history, index: history.index + 1 }
    : history;
}
