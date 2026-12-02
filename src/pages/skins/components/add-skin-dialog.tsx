import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  Button,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
  Input,
  Spinner,
} from "@createrington/ui";
import { FileUp } from "lucide-react";
import { useFileDrop } from "@/hooks/use-file-drop";
import { failureText } from "@/lib/failure";
import { blankSheet } from "@/lib/skin-model/paint";
import { sheetOf } from "@/lib/skin-model/sheets";
import {
  getPlayerSkin,
  LONGEST_PLAYER_NAME,
  type PlayerSkin,
  type Skin,
} from "@/lib/skins";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { Field } from "@/components/filter-fields";
import { DialogBottom, DialogContent, DialogTop } from "@/components/ui/dialog";
import { Tabs, UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { SkinFigure } from "@/pages/skins/components/skin-figure";
import { SkinTile } from "@/pages/skins/components/skin-tile";

const NOT_FOUND = msg`Could not load the skin. Try again.`;
const DIALOG_HEIGHT = { height: "30rem" };
const TILES =
  "grid grid-cols-[repeat(auto-fill,minmax(clamp(84px,7.5cqw,128px),1fr))] gap-3";

type AddTab = "import" | "player" | "new";

const TABS: { id: AddTab; label: MessageDescriptor }[] = [
  {
    id: "import",
    label: msg({ message: "Import", comment: "Tab: add a skin from a file" }),
  },
  {
    id: "player",
    label: msg({
      message: "Player",
      comment: "Tab: add the skin of another player, found by name",
    }),
  },
  {
    id: "new",
    label: msg({ message: "New", comment: "Tab: start a new skin" }),
  },
];

interface AddProps {
  onChoose: () => void;
  onDrop: (paths: string[]) => void;
  onFound: (player: PlayerSkin) => Promise<void>;
  bases: Skin[];
  isWorn: (skin: Skin) => boolean;
  onNew: (base: Skin | null) => void;
  onClose: () => void;
}

interface AddSkinDialogProps extends AddProps {
  open: boolean;
}

function ImportTab({
  onChoose,
  onDrop,
  onClose,
}: Pick<AddProps, "onChoose" | "onDrop" | "onClose">) {
  const dragging = useFileDrop(true, onDrop);
  return (
    <>
      <div
        className={cn(
          "text-muted-foreground m-4 flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed text-center",
          dragging ? "border-primary bg-primary/5" : "border-border",
        )}
      >
        <FileUp className="size-9" />
        <span className="text-foreground font-medium">
          {t`Drop a skin file here`}
        </span>
        <span className="text-[13px]">{t`.png file`}</span>
        <Button variant="outline" size="sm" className="mt-2" onClick={onChoose}>
          {t`Browse`}
        </Button>
      </div>
      <DialogBottom>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
      </DialogBottom>
    </>
  );
}

function PlayerTab({
  onFound,
  onClose,
}: Pick<AddProps, "onFound" | "onClose">) {
  const [name, setName] = useState("");
  const [asking, setAsking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const gone = useRef(false);
  const asked = name.trim();

  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
    };
  }, []);

  function ask() {
    if (asked === "" || asking) return;
    setAsking(true);
    setProblem(null);
    getPlayerSkin(asked)
      .then((player) => (gone.current ? undefined : onFound(player)))
      .then(() => {
        if (!gone.current) onClose();
      })
      .catch((error: unknown) => {
        setProblem(failureText(error, i18n._(NOT_FOUND)));
        setAsking(false);
      });
  }

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto px-5 py-4">
        <Field label={t`Player name`}>
          <Input
            value={name}
            aria-label={t`Player name`}
            className="h-8"
            maxLength={LONGEST_PLAYER_NAME}
            spellCheck={false}
            autoComplete="off"
            autoFocus
            onChange={(event) => {
              setName(event.target.value);
              setProblem(null);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") ask();
            }}
          />
        </Field>
        <p
          aria-live="polite"
          className="text-destructive h-5 truncate text-[13px] leading-5"
        >
          {problem}
        </p>
      </div>
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs">
          {t`Opens a copy of the player's skin in the editor`}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Button
          size="sm"
          className="w-17"
          disabled={asked === "" || asking}
          onClick={ask}
        >
          {asking ? (
            <Spinner />
          ) : (
            t({
              message: "Open",
              comment:
                "Button: opens the skin of the named player in the editor",
            })
          )}
        </Button>
      </DialogBottom>
    </>
  );
}

function BlankTile({
  picked,
  onPick,
}: {
  picked: boolean;
  onPick: () => void;
}) {
  const sheet = useMemo(() => sheetOf(blankSheet("classic")), []);
  const [turned, setTurned] = useState(false);
  return (
    <button
      type="button"
      aria-pressed={picked}
      className="group focus-ring flex min-w-0 flex-col gap-1.5 rounded-lg text-left outline-none"
      onClick={onPick}
      onPointerEnter={() => setTurned(true)}
      onPointerLeave={() => setTurned(false)}
    >
      <span
        className={cn(
          "border-border relative aspect-[3/4] rounded-lg border transition-colors group-hover:bg-hover",
          picked ? "border-primary ring-primary ring-1" : "border-dashed",
        )}
      >
        <SkinFigure
          sheet={sheet}
          variant="classic"
          turned={turned}
          className={cn(
            "inset-y-[6%] transition-opacity",
            !picked && "opacity-50 group-hover:opacity-100",
          )}
        />
      </span>
      <span className="truncate text-[12.5px] leading-tight">
        {t({ message: "Blank", comment: "Tile: start from an empty skin" })}
      </span>
    </button>
  );
}

function NewTab({
  bases,
  isWorn,
  onNew,
  onClose,
}: Pick<AddProps, "bases" | "isWorn" | "onNew" | "onClose">) {
  const [base, setBase] = useState<Skin | null>(null);
  return (
    <>
      <div className="@container min-h-0 flex-1 overflow-y-auto px-5 py-4">
        <Field label={t`Pick a starting point`}>
          <div className={TILES}>
            <BlankTile picked={base === null} onPick={() => setBase(null)} />
            {bases.map((skin) => (
              <SkinTile
                key={skin.key}
                skin={skin}
                label={skin.name ?? t`A trending skin`}
                caption={skin.name ?? skin.caption ?? ""}
                picked={base?.key === skin.key}
                worn={isWorn(skin)}
                onPick={() => setBase(skin)}
              />
            ))}
          </div>
        </Field>
      </div>
      <DialogBottom>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Button
          size="sm"
          className="w-17"
          onClick={() => {
            onNew(base);
            onClose();
          }}
        >
          {t`Create`}
        </Button>
      </DialogBottom>
    </>
  );
}

function AddSkin({
  bases,
  isWorn,
  onChoose,
  onDrop,
  onFound,
  onNew,
  onClose,
}: AddProps) {
  const [tab, setTab] = useState<AddTab>("import");
  return (
    <>
      <DialogTop>
        <DialogTitle className="text-base font-semibold">
          {t`Add skin`}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {t`Import a skin file, open the skin of a player, or start a new skin`}
        </DialogDescription>
        <Tabs value={tab} className="contents" onValueChange={setTab}>
          <UnderlineTabsList className="ml-7">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {i18n._(label)}
              </UnderlineTab>
            ))}
          </UnderlineTabsList>
        </Tabs>
      </DialogTop>
      {tab === "import" ? (
        <ImportTab onChoose={onChoose} onDrop={onDrop} onClose={onClose} />
      ) : tab === "player" ? (
        <PlayerTab onFound={onFound} onClose={onClose} />
      ) : (
        <NewTab bases={bases} isWorn={isWorn} onNew={onNew} onClose={onClose} />
      )}
    </>
  );
}

export function AddSkinDialog({ open, ...props }: AddSkinDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) props.onClose();
      }}
    >
      <DialogContent
        className="flex flex-col gap-0 p-0 text-sm"
        style={DIALOG_HEIGHT}
        onInteractOutside={keepOpenOnTitleBar}
      >
        <AddSkin {...props} />
      </DialogContent>
    </Dialog>
  );
}
