import { useEffect, useState } from "react";
import { dayOf } from "@/lib/format";

const CHECK_INTERVAL_MS = 60_000;

export function useToday(): number {
  const [today, setToday] = useState(() => dayOf(new Date()));

  useEffect(() => {
    const timer = setInterval(
      () => setToday(dayOf(new Date())),
      CHECK_INTERVAL_MS,
    );
    return () => clearInterval(timer);
  }, []);

  return today;
}
