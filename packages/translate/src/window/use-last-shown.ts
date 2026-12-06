import { useState } from "react";

/** The last value that was not `null`: what a dialog showed stays in it while it closes. */
export function useLastShown<T>(value: T | null): T | null {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) setLast(value);
  return value ?? last;
}
