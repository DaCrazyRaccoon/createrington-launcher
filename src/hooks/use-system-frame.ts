import { useSyncExternalStore } from "react";
import { onFrameChange, usesSystemFrameNow } from "@/lib/frame";

export function useSystemFrame(): boolean {
  return useSyncExternalStore(onFrameChange, usesSystemFrameNow);
}
