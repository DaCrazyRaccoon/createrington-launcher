import { useSyncExternalStore } from "react";
import { lastSpoken, onSpoken } from "@/lib/announce";

export function Announcer() {
  const spoken = useSyncExternalStore(onSpoken, lastSpoken);

  return (
    <div
      role="status"
      aria-live="polite"
      aria-atomic="true"
      className="sr-only"
    >
      {spoken.text && <p key={spoken.id}>{spoken.text}</p>}
    </div>
  );
}
