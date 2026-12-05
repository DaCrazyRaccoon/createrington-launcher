import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import { Pencil, Trash2 } from "lucide-react";
import type { Skin, SkinVariant } from "@/lib/skins";
import { Blocked } from "@/components/ui/blocked";
import { Hint } from "@/components/ui/hint";
import { ArmsToggle } from "@/pages/skins/components/arms-toggle";
import { SkinModel } from "@/pages/skins/components/skin-model";
import { SkinName } from "@/pages/skins/components/skin-name";
import { useSkinSheet } from "@/pages/skins/hooks/use-skin-sheet";

export const UNNAMED_SKIN = msg`Trending skin`;

interface SkinStageProps {
  skin: Skin;
  variant: SkinVariant;
  worn: boolean;
  wearing: boolean;
  blocked: string | null;
  spinning: boolean;
  naming: boolean;
  onTouch: () => void;
  onVariant: (variant: SkinVariant) => void;
  onWear: () => void;
  onEdit: () => void;
  onRename?: (name: string) => Promise<void>;
  onNamed: () => void;
  onRemove?: () => void;
}

export function SkinStage({
  skin,
  variant,
  worn,
  wearing,
  blocked,
  spinning,
  naming,
  onTouch,
  onVariant,
  onWear,
  onEdit,
  onRename,
  onNamed,
  onRemove,
}: SkinStageProps) {
  const sheet = useSkinSheet(skin.picture);
  const name = skin.name ?? i18n._(UNNAMED_SKIN);
  const fits = worn && variant === skin.variant;

  return (
    <section
      aria-label={t`Picked skin`}
      className="border-border flex w-[clamp(250px,30cqw,460px)] shrink-0 flex-col gap-3 border-r px-5 pb-5"
    >
      <SkinModel
        sheet={sheet}
        variant={variant}
        label={t`${name}, shown from all sides`}
        spinning={spinning}
        onTouch={onTouch}
      />
      <div className="flex items-start gap-2.5">
        <div className="min-w-0 flex-1">
          {onRename ? (
            <SkinName
              name={name}
              typing={naming}
              className="text-[15px] font-semibold"
              onRename={onRename}
              onDone={onNamed}
            />
          ) : (
            <h2 className="truncate py-0.5 text-[15px] font-semibold">
              {name}
            </h2>
          )}
          <p className="text-muted-foreground h-5 truncate text-[12.5px] leading-5">
            {skin.note}
          </p>
        </div>
        {onRemove && (
          <Hint text={t`Remove`} side="top">
            <Button
              variant="outline"
              tone="destructive"
              aria-label={t`Remove`}
              className="h-8 px-2.5"
              disabled={wearing}
              onClick={onRemove}
            >
              <Trash2 />
            </Button>
          </Hint>
        )}
      </div>
      <ArmsToggle variant={variant} onChange={onVariant} />
      <div className="flex items-start gap-2.5">
        <Blocked reason={fits ? null : blocked}>
          <Button
            className="h-8 flex-1"
            disabled={fits || wearing}
            onClick={onWear}
          >
            {fits
              ? t({
                  message: "Applied",
                  comment: "Button state: this skin is on the account",
                })
              : wearing
                ? t({
                    message: "Applying",
                    comment:
                      "Button state: the skin is being put on the account",
                  })
                : t({
                    message: "Apply",
                    comment: "Button: put this skin on the account",
                  })}
          </Button>
        </Blocked>
        <Button
          variant="outline"
          className="h-8"
          disabled={wearing || sheet === null}
          onClick={onEdit}
        >
          <Pencil />
          {t`Edit`}
        </Button>
      </div>
    </section>
  );
}
