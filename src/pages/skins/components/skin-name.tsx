import { t } from "@lingui/core/macro";
import { useEffect, useRef, useState } from "react";
import { cn } from "@createrington/ui";
import { LONGEST_SKIN_NAME } from "@/lib/skins";

interface SkinNameProps {
  name: string;
  typing?: boolean;
  className?: string;
  onRename: (name: string) => void | Promise<void>;
  onDone?: () => void;
}

export function SkinName({
  name,
  typing = false,
  className,
  onRename,
  onDone,
}: SkinNameProps) {
  const field = useRef<HTMLInputElement>(null);
  const dropped = useRef(false);
  const [draft, setDraft] = useState<string | null>(null);

  useEffect(() => {
    if (!typing) return;
    field.current?.focus();
    field.current?.select();
  }, [typing]);

  return (
    <input
      ref={field}
      type="text"
      aria-label={t`Name of the skin`}
      value={draft ?? name}
      maxLength={LONGEST_SKIN_NAME}
      spellCheck={false}
      autoComplete="off"
      className={cn(
        "focus-ring -mx-1.5 field-sizing-content max-w-full min-w-16 rounded-md bg-transparent px-1.5 py-0.5 outline-none hover:bg-hover focus:bg-hover",
        className,
      )}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => {
        const typed = dropped.current ? "" : (draft ?? "").trim();
        dropped.current = false;
        if (typed === "" || typed === name) {
          setDraft(null);
        } else {
          setDraft(typed);
          void Promise.resolve(onRename(typed)).finally(() =>
            setDraft((now) => (now === typed ? null : now)),
          );
        }
        onDone?.();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.currentTarget.blur();
        } else if (event.key === "Escape") {
          event.preventDefault();
          dropped.current = true;
          event.currentTarget.blur();
        }
      }}
    />
  );
}
