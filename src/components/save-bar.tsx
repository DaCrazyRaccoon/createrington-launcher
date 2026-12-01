import { useEffect, useRef, useState } from "react";
import { t } from "@lingui/core/macro";
import { Button, cn } from "@createrington/ui";
import { Save, Undo2 } from "lucide-react";
import type { Draft } from "@/hooks/use-draft";
import type { DraftValues } from "@/lib/draft";

const LIT = {
  outlineColor: "var(--primary)",
  backgroundColor: "color-mix(in oklab, var(--secondary) 80%, var(--primary))",
};
const DARK = { outlineColor: "transparent" };
const FLASH: Keyframe[] = [
  DARK,
  { ...LIT, offset: 0.2 },
  { ...DARK, offset: 0.5 },
  { ...LIT, offset: 0.7 },
  DARK,
];
const FLASH_MS = 700;

export type SaveBarDraft = Pick<
  Draft<DraftValues>,
  "changed" | "saving" | "flashes" | "revert" | "save"
> & { refusal: { message: string } | null };

interface SaveBarProps {
  draft: SaveBarDraft;
  fade: string;
  className?: string;
}

export function SaveBar({ draft, fade, className }: SaveBarProps) {
  const bar = useRef<HTMLDivElement>(null);
  const shown = draft.changed || draft.saving;
  const now = { saving: draft.saving, problem: draft.refusal?.message ?? null };
  const [kept, setKept] = useState(now);
  if (shown && (kept.saving !== now.saving || kept.problem !== now.problem)) {
    setKept(now);
  }
  const { saving, problem } = shown ? now : kept;

  useEffect(() => {
    if (draft.flashes === 0) return;
    bar.current?.animate(FLASH, { duration: FLASH_MS, easing: "ease-out" });
  }, [draft.flashes]);

  return (
    <>
      <div
        className={cn(
          "pointer-events-none absolute inset-x-0 bottom-0 h-21 bg-linear-to-t from-45% to-transparent transition-opacity duration-150 motion-reduce:transition-none",
          fade,
          !shown && "opacity-0",
        )}
      />
      <div
        ref={bar}
        role="status"
        inert={!shown}
        className={cn(
          "bg-secondary border-border absolute bottom-4 flex h-13 items-center gap-2 rounded-lg border pr-2 pl-4 text-sm shadow-lg outline-2 outline-transparent transition-[opacity,translate] duration-150 ease-out motion-reduce:transition-none",
          !shown && "pointer-events-none translate-y-2.5 opacity-0",
          className,
        )}
      >
        <p
          className={cn(
            "mr-1 min-w-0 flex-1 truncate",
            problem && "text-destructive",
          )}
        >
          {problem ?? t`Unsaved changes`}
        </p>
        <Button
          variant="ghost"
          size="sm"
          className="transition-colors"
          onClick={draft.revert}
        >
          <Undo2 />
          {t`Discard`}
        </Button>
        <Button tone="primary" size="sm" loading={saving} onClick={draft.save}>
          <Save />
          {t`Save`}
        </Button>
      </div>
    </>
  );
}
