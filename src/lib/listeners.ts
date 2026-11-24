export interface ListenerSet<T = void> {
  add: (listener: (value: T) => void) => () => void;
  tell: (value: T) => void;
}

export function listenerSet<T = void>(): ListenerSet<T> {
  const listeners = new Set<(value: T) => void>();
  return {
    add(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    tell(value) {
      listeners.forEach((listener) => listener(value));
    },
  };
}
