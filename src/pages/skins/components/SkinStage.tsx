import { Button, cn } from "@createrington/ui";
import { Trash2 } from "lucide-react";
import type { Skin, SkinVariant } from "@/lib/skins";
import { Blocked } from "@/components/ui/blocked";
import { Pill } from "@/components/ui/pill";
import { SkinModel } from "@/pages/skins/components/SkinModel";
import { useSkinSheet } from "@/pages/skins/hooks/use-skin-sheet";

const ARMS: { variant: SkinVariant; label: string }[] = [
  { variant: "classic", label: "Classic arms" },
  { variant: "slim", label: "Slim arms" },
];

export const UNNAMED_SKIN = "Trending skin";

interface SkinStageProps {
  skin: Skin;
  variant: SkinVariant;
  worn: boolean;
  wearing: boolean;
  blocked: string | null;
  spinning: boolean;
  onTouch: () => void;
  onVariant: (variant: SkinVariant) => void;
  onWear: () => void;
  onRemove?: () => void;
}

export function SkinStage({
  skin,
  variant,
  worn,
  wearing,
  blocked,
  spinning,
  onTouch,
  onVariant,
  onWear,
  onRemove,
}: SkinStageProps) {
  const sheet = useSkinSheet(skin.picture);
  const name = skin.name ?? UNNAMED_SKIN;
  const fits = worn && variant === skin.variant;

  return (
    <section
      aria-label="Picked skin"
      className="border-border flex w-[250px] shrink-0 flex-col gap-3 border-r px-5 pb-5 @min-[800px]:w-[300px]"
    >
      <SkinModel
        sheet={sheet}
        variant={variant}
        label={`${name}, shown from all sides`}
        spinning={spinning}
        onTouch={onTouch}
      />
      <div className="min-w-0">
        <h2 className="truncate text-[15px] font-semibold">{name}</h2>
        <p className="text-muted-foreground flex h-5 items-center text-[12.5px]">
          {worn ? <Pill tone="success">In use</Pill> : skin.note}
        </p>
      </div>
      <div
        role="radiogroup"
        aria-label="Arms"
        className="border-input grid grid-cols-2 overflow-hidden rounded-lg border"
      >
        {ARMS.map(({ variant: arms, label }, index) => (
          <button
            key={arms}
            type="button"
            role="radio"
            aria-checked={variant === arms}
            className={cn(
              "text-muted-foreground focus-ring-inset h-[30px] text-[13px] outline-none hover:bg-hover",
              index > 0 && "border-input border-l",
              variant === arms &&
                "bg-selected text-foreground hover:bg-selected",
            )}
            onClick={() => onVariant(arms)}
          >
            {label}
          </button>
        ))}
      </div>
      <div className="flex items-start gap-2.5">
        <Blocked reason={fits ? null : blocked}>
          <Button
            className="h-8 flex-1"
            disabled={fits || wearing}
            onClick={onWear}
          >
            {fits ? "In use" : wearing ? "Changing" : "Use this skin"}
          </Button>
        </Blocked>
        {onRemove && (
          <Button
            variant="outline"
            tone="destructive"
            className="h-8"
            disabled={wearing}
            onClick={onRemove}
          >
            <Trash2 />
            Remove
          </Button>
        )}
      </div>
    </section>
  );
}
