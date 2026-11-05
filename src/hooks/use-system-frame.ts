import { useSyncExternalStore } from "react";
import { onFrameChange, systemFrameNow } from "@/lib/frame";

export function useSystemFrame(): boolean {
  return useSyncExternalStore(onFrameChange, systemFrameNow);
}
