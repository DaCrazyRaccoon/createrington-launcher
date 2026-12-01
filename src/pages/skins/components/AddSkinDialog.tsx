import { useEffect, useRef, useState } from "react";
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
import {
  getPlayerSkin,
  LONGEST_PLAYER_NAME,
  type PlayerSkin,
  type SkinVariant,
} from "@/lib/skins";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { Field } from "@/components/filter-fields";
import { DialogBottom, DialogContent, DialogTop } from "@/components/ui/dialog";
import { Tabs, UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { ArmsToggle } from "@/pages/skins/components/ArmsToggle";

const NOT_FOUND = "Could not load the skin. Try again.";
const DIALOG_HEIGHT = { height: "24rem" };

type AddTab = "import" | "player" | "new";

const TABS: { id: AddTab; label: string }[] = [
  { id: "import", label: "Import" },
  { id: "player", label: "Player" },
  { id: "new", label: "New" },
];

interface AddProps {
  onChoose: () => void;
  onDrop: (paths: string[]) => void;
  onFound: (player: PlayerSkin) => Promise<void>;
  onNew: (variant: SkinVariant) => void;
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
          Drop a skin file here
        </span>
        <span className="text-[13px]">.png file</span>
        <Button variant="outline" size="sm" className="mt-2" onClick={onChoose}>
          Browse
        </Button>
      </div>
      <DialogBottom>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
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
        setProblem(failureText(error, NOT_FOUND));
        setAsking(false);
      });
  }

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto px-5 py-4">
        <Field label="Player name">
          <Input
            value={name}
            aria-label="Player name"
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
          Opens a copy of the player&apos;s skin in the editor
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button
          size="sm"
          className="w-17"
          disabled={asked === "" || asking}
          onClick={ask}
        >
          {asking ? <Spinner /> : "Open"}
        </Button>
      </DialogBottom>
    </>
  );
}

function NewTab({ onNew, onClose }: Pick<AddProps, "onNew" | "onClose">) {
  const [variant, setVariant] = useState<SkinVariant>("classic");
  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-5 py-4">
        <Field label="Arms">
          <div className="w-52">
            <ArmsToggle variant={variant} onChange={setVariant} />
          </div>
        </Field>
      </div>
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs">
          Opens an empty skin in the editor
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button
          size="sm"
          className="w-17"
          onClick={() => {
            onNew(variant);
            onClose();
          }}
        >
          Create
        </Button>
      </DialogBottom>
    </>
  );
}

function AddSkin({ onChoose, onDrop, onFound, onNew, onClose }: AddProps) {
  const [tab, setTab] = useState<AddTab>("import");
  return (
    <>
      <DialogTop>
        <DialogTitle className="text-base font-semibold">Add skin</DialogTitle>
        <DialogDescription className="sr-only">
          Import a skin file, open the skin of a player, or start an empty skin
        </DialogDescription>
        <Tabs value={tab} className="contents" onValueChange={setTab}>
          <UnderlineTabsList className="ml-7">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {label}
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
        <NewTab onNew={onNew} onClose={onClose} />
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
