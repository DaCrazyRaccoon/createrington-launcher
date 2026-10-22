import { useEffect, useState } from "react";
import { Button, cn } from "@createrington/ui";
import { retryLabel } from "@/lib/failure";

interface RetryButtonProps {
  at: number | null;
  className?: string;
  onClick: () => void;
}

const TICK_MS = 1000;

function useNow(until: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  const [counted, setCounted] = useState(until);

  if (until !== counted) {
    setCounted(until);
    setNow(() => Date.now());
  }

  useEffect(() => {
    if (until === null || Date.now() >= until) return;
    const timer = setInterval(() => {
      const now = Date.now();
      setNow(now);
      if (now >= until) clearInterval(timer);
    }, TICK_MS);
    return () => clearInterval(timer);
  }, [until]);

  return now;
}

export function RetryButton({ at, className, onClick }: RetryButtonProps) {
  const now = useNow(at);
  const waiting = at !== null && now < at;

  return (
    <Button
      variant="outline"
      size="sm"
      className={cn("tabular-nums", className)}
      disabled={waiting}
      onClick={onClick}
    >
      {retryLabel(at, now)}
    </Button>
  );
}
