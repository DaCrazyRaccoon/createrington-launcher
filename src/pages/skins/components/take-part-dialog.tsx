import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useMemo, useRef, useState } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogTitle,
  Input,
} from "@createrington/ui";
import { failureText } from "@/lib/failure";
import { regionsOf, withPartsOf } from "@/lib/skin-model/paint";
import {
  layerChoices,
  selectLabel,
  takenLabel,
} from "@/lib/skin-model/paint-labels";
import type { Layer } from "@/lib/skin-model/parts";
import { pixelsOf, sheetOf } from "@/lib/skin-model/sheets";
import {
  getPlayerSkin,
  LONGEST_PLAYER_NAME,
  type Skin,
  type SkinVariant,
} from "@/lib/skins";
import { Caption } from "@/components/ui/caption";
import { DialogBottom, DialogContent, DialogTop } from "@/components/ui/dialog";
import { Choice } from "@/pages/skins/components/choice";
import { PartFigure } from "@/pages/skins/components/part-figure";
import { SkinModel } from "@/pages/skins/components/skin-model";
import { SkinTile } from "@/pages/skins/components/skin-tile";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";
import { useSkinSheet } from "@/pages/skins/hooks/use-skin-sheet";

const NOT_FOUND = msg`Could not load the skin. Try again.`;
const DIMMED = 0.5;

export interface SkinGroup {
  title: string;
  skins: Skin[];
}

interface Source {
  key: string;
  picture: string;
  variant: SkinVariant;
}

interface TakeProps {
  editor: SkinEditorState;
  groups: SkinGroup[];
  onClose: () => void;
}

interface TakePartDialogProps extends TakeProps {
  open: boolean;
}

function TakePart({ editor, groups, onClose }: TakeProps) {
  const [source, setSource] = useState<Source | null>(
    () => groups.flatMap((group) => group.skins)[0] ?? null,
  );
  const [parts, setParts] = useState<ReadonlySet<number>>(() => new Set([0]));
  const [layer, setLayer] = useState<Layer>("both");
  const [name, setName] = useState("");
  const [asking, setAsking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [spinning, setSpinning] = useState(true);
  const picks = useRef(0);
  const sheet = useSkinSheet(source?.picture ?? null);
  const asked = name.trim();
  const { pixels, regions } = editor;

  const mixed = useMemo(() => {
    if (!sheet || !source) return null;
    return withPartsOf(
      pixels,
      regions,
      pixelsOf(sheet),
      regionsOf(source.variant),
      { shown: parts, layer },
    );
  }, [pixels, regions, sheet, source, parts, layer]);
  const preview = useMemo(() => sheetOf(mixed ?? pixels), [mixed, pixels]);

  function find() {
    if (asked === "" || asking) return;
    setAsking(true);
    setProblem(null);
    picks.current += 1;
    const mine = picks.current;
    getPlayerSkin(asked)
      .then((player) => {
        if (picks.current !== mine) return;
        setSource({
          key: `player:${player.name}`,
          picture: player.url,
          variant: player.variant,
        });
      })
      .catch((error: unknown) =>
        setProblem(failureText(error, i18n._(NOT_FOUND))),
      )
      .finally(() => setAsking(false));
  }

  return (
    <>
      <DialogTop stacked>
        <DialogTitle className="text-base font-semibold">
          {t`Copy parts`}
        </DialogTitle>
        <DialogDescription>
          {t`Select a skin and the parts to copy onto yours.`}
        </DialogDescription>
      </DialogTop>
      <div className="flex min-h-0 flex-1">
        <div className="@container flex min-w-0 flex-1 flex-col gap-4 overflow-y-auto px-5 pt-4 pb-5">
          <div className="flex flex-col gap-1">
            <div className="flex gap-2">
              <Input
                value={name}
                aria-label={t`Player name`}
                placeholder={t`Player name`}
                className="h-8"
                maxLength={LONGEST_PLAYER_NAME}
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => {
                  setName(event.target.value);
                  setProblem(null);
                }}
                onKeyDown={(event) => {
                  if (event.key !== "Enter") return;
                  event.preventDefault();
                  find();
                }}
              />
              <Button
                variant="outline"
                className="h-8"
                disabled={asked === "" || asking}
                onClick={find}
              >
                {asking
                  ? t({
                      message: "Searching",
                      comment:
                        "Button while a player is being looked up by name",
                    })
                  : t({
                      message: "Search",
                      comment: "Button: look up a player by name",
                    })}
              </Button>
            </div>
            <p
              aria-live="polite"
              className="text-destructive h-5 truncate text-[13px] leading-5"
            >
              {problem}
            </p>
          </div>
          {groups.map((group) => (
            <section
              key={group.title}
              aria-label={group.title}
              className="flex flex-col gap-2.5"
            >
              <Caption as="h3">{group.title}</Caption>
              <div className="grid grid-cols-[repeat(auto-fill,minmax(clamp(84px,7.5cqw,128px),1fr))] gap-3">
                {group.skins.map((skin) => (
                  <SkinTile
                    key={skin.key}
                    skin={skin}
                    label={skin.name ?? t`A trending skin`}
                    caption={skin.name ?? ""}
                    picked={source?.key === skin.key}
                    worn={false}
                    onPick={() => {
                      picks.current += 1;
                      setSource(skin);
                    }}
                  />
                ))}
              </div>
            </section>
          ))}
        </div>
        <div className="border-border bg-background flex w-60 shrink-0 flex-col border-l">
          <div className="relative flex min-h-0 flex-1 flex-col">
            <SkinModel
              sheet={preview}
              variant={editor.variant}
              label={t`Your skin with the selected parts`}
              spinning={spinning}
              onTouch={() => setSpinning(false)}
            />
          </div>
          <div className="border-border flex items-center gap-3 border-t px-4 py-3">
            <PartFigure
              sheet={sheet}
              revision={0}
              variant={source?.variant ?? editor.variant}
              lit={parts}
              dimmed={DIMMED}
              ringed
              className="w-12"
              labelOf={(part) => selectLabel(part, parts.has(part))}
              onPick={(part) =>
                setParts((now) => {
                  const next = new Set(now);
                  if (!next.delete(part)) next.add(part);
                  return next;
                })
              }
            />
            <Choice
              label={t`Layer to copy`}
              options={layerChoices()}
              value={layer}
              className="min-w-0 flex-1 grid-cols-3"
              onChange={setLayer}
            />
          </div>
        </div>
      </div>
      <DialogBottom className="justify-end gap-2.5">
        <Button variant="outline" className="h-8" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Button
          className="h-8"
          disabled={mixed === null || parts.size === 0}
          onClick={() => {
            if (mixed) editor.take(mixed);
            onClose();
          }}
        >
          {takenLabel(parts)}
        </Button>
      </DialogBottom>
    </>
  );
}

export function TakePartDialog({ open, ...props }: TakePartDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) props.onClose();
      }}
    >
      <DialogContent size="large" className="text-sm">
        <TakePart {...props} />
      </DialogContent>
    </Dialog>
  );
}
