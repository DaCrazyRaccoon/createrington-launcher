import { Button } from "@createrington/ui";
import {
  FileCheck,
  GitPullRequest,
  History,
  TriangleAlert,
} from "lucide-react";
import type { PoFile } from "../save";
import { countedLabel, numberLabel } from "../wording";
import { DialogLine, WindowDialog } from "./dialog";
import { useLastShown } from "./use-last-shown";

export interface Saved extends PoFile {
  /** The name the translator saved the file under. */
  savedAs: string;
  /** How many texts the catalogue has. */
  of: number;
}

interface SavedDialogProps {
  saved: Saved | null;
  /** Where the file of a language lies in the repository, like `src/locales`. */
  folder: string;
  onShow: () => void;
  onHowTo: () => void;
  onClose: () => void;
}

function leftOutLine(count: number): string {
  return countedLabel(
    count,
    "text with a problem is not in it. It stays kept here until it is right.",
    "texts with a problem are not in it. They stay kept here until they are right.",
  );
}

export function SavedDialog({
  saved,
  folder,
  onShow,
  onHowTo,
  onClose,
}: SavedDialogProps) {
  const shown = useLastShown(saved);
  if (shown === null) return null;

  return (
    <WindowDialog
      open={saved !== null}
      title={`${shown.savedAs} saved`}
      description={`${numberLabel(shown.translated)} of ${numberLabel(shown.of)} texts are translated, ${numberLabel(shown.fresh)} of them new since the build.`}
      buttons={
        <>
          <Button variant="ghost" size="sm" onClick={onHowTo}>
            How to send it
          </Button>
          <Button variant="outline" size="sm" onClick={onShow}>
            Show in folder
          </Button>
          <Button size="sm" onClick={onClose}>
            Done
          </Button>
        </>
      }
      onClose={onClose}
    >
      <DialogLine>
        <FileCheck className="text-muted-foreground" />
        The file passes the same check the repository runs.
      </DialogLine>
      {shown.leftOut > 0 && (
        <DialogLine>
          <TriangleAlert className="text-destructive" />
          {leftOutLine(shown.leftOut)}
        </DialogLine>
      )}
      <DialogLine>
        <History className="text-muted-foreground" />
        The file holds the texts of this build. Newer texts are added when it is
        taken in, and can be translated in a later build.
      </DialogLine>
      <DialogLine>
        <GitPullRequest className="text-muted-foreground" />
        <span>
          Send it as a pull request that replaces{" "}
          <span className="font-mono text-xs">
            {folder}/{shown.name}
          </span>
          , or attach it to an issue on GitHub.
        </span>
      </DialogLine>
    </WindowDialog>
  );
}
