import { t } from "@lingui/core/macro";
import { useState, type MouseEvent } from "react";
import { cn } from "@createrington/ui";
import type { Skin } from "@/lib/skins";
import { SkinFigure } from "@/pages/skins/components/skin-figure";
import { useSkinSheet } from "@/pages/skins/hooks/use-skin-sheet";

interface SkinTileProps {
  skin: Skin;
  label: string;
  caption: string;
  picked: boolean;
  worn: boolean;
  onPick: () => void;
  onMenu?: (event: MouseEvent) => void;
}

export function SkinTile({
  skin,
  label,
  caption,
  picked,
  worn,
  onPick,
  onMenu,
}: SkinTileProps) {
  const sheet = useSkinSheet(skin.picture);
  const [turned, setTurned] = useState(false);

  return (
    <button
      type="button"
      aria-pressed={picked}
      aria-label={worn ? t`${label}, applied` : label}
      className="group focus-ring flex min-w-0 flex-col gap-1.5 rounded-lg text-left outline-none"
      onClick={onPick}
      onContextMenu={onMenu}
      onPointerEnter={() => setTurned(true)}
      onPointerLeave={() => setTurned(false)}
    >
      <span
        className={cn(
          "bg-card border-border relative aspect-[3/4] rounded-lg border transition-colors group-hover:bg-hover",
          picked && "border-primary ring-primary ring-1",
        )}
      >
        <SkinFigure
          sheet={sheet}
          variant={skin.variant}
          turned={turned}
          className="inset-y-[6%]"
        />
      </span>
      <span className="flex min-w-0 flex-col">
        <span
          className={cn(
            "truncate text-[12.5px] leading-tight tabular-nums",
            skin.name === null && "text-muted-foreground",
          )}
        >
          {caption}
        </span>
        <span className="text-success h-4 text-[11.5px] leading-4">
          {worn &&
            t({
              message: "Applied",
              comment: "Under a skin tile: this skin is on the account",
            })}
        </span>
      </span>
    </button>
  );
}
