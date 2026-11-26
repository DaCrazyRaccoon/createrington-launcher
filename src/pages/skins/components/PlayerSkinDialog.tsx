import { useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Input,
} from "@createrington/ui";
import { failureText } from "@/lib/failure";
import {
  getPlayerSkin,
  LONGEST_PLAYER_NAME,
  type PlayerSkin,
} from "@/lib/skins";
import { Field } from "@/components/filter-fields";
import { AlertDialogContent } from "@/components/ui/dialog";

const NOT_FOUND = "The skin could not be loaded. Try again.";

interface AskProps {
  onFound: (player: PlayerSkin) => Promise<void>;
  onClose: () => void;
}

interface PlayerSkinDialogProps extends AskProps {
  open: boolean;
}

function AskForPlayer({ onFound, onClose }: AskProps) {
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
      <AlertDialogHeader>
        <AlertDialogTitle>Skin of a player</AlertDialogTitle>
        <AlertDialogDescription>
          Type a Minecraft name. The skin opens in the editor as a copy, and
          nothing changes for that player.
        </AlertDialogDescription>
      </AlertDialogHeader>
      <div className="flex flex-col gap-1.5">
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
              if (event.key === "Enter") {
                event.preventDefault();
                ask();
              }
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
      <AlertDialogFooter>
        <AlertDialogCancel>Cancel</AlertDialogCancel>
        <AlertDialogAction
          disabled={asked === "" || asking}
          onClick={(event) => {
            event.preventDefault();
            ask();
          }}
        >
          {asking ? "Looking" : "Open in the editor"}
        </AlertDialogAction>
      </AlertDialogFooter>
    </>
  );
}

export function PlayerSkinDialog({
  open,
  onFound,
  onClose,
}: PlayerSkinDialogProps) {
  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <AlertDialogContent>
        <AskForPlayer onFound={onFound} onClose={onClose} />
      </AlertDialogContent>
    </AlertDialog>
  );
}
