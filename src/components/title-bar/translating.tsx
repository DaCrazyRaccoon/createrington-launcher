import { useSyncExternalStore } from "react";
import { Languages } from "lucide-react";
import {
  onTranslatingChange,
  openTranslateWindow,
  translatingLabelNow,
} from "@/lib/translate-mode";
import { showFailure } from "@/components/toasts/show";
import { Pill } from "@/components/ui/pill";

export function Translating() {
  const label = useSyncExternalStore(onTranslatingChange, translatingLabelNow);
  if (label === null) return null;
  return (
    <button
      type="button"
      className="focus-visible:ring-focus mr-2 rounded-full outline-none focus-visible:ring-2"
      onClick={() => openTranslateWindow().catch(showFailure)}
    >
      <Pill tone="primary">
        <Languages className="size-3" />
        {label}
      </Pill>
    </button>
  );
}
