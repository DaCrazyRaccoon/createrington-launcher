import { useState } from "react";

export function useLastShown<T>(value: T, showing = value !== null): T {
  const [last, setLast] = useState(value);
  if (showing && value !== last) setLast(value);
  return showing ? value : last;
}
