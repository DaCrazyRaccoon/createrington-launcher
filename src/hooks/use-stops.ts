import { useState } from "react";

export function useStops(running: boolean): number {
  const [wasRunning, setWasRunning] = useState(running);
  const [stops, setStops] = useState(0);
  if (running !== wasRunning) {
    setWasRunning(running);
    if (!running) setStops(stops + 1);
  }
  return stops;
}
