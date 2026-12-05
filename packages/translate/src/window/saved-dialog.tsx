import { useState } from "react";
import {
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import { FileCheck, GitPullRequest, TriangleAlert } from "lucide-react";
import type { PoFile } from "../save";
import { numberLabel } from "../wording";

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

const LINE =
  "flex items-start gap-2 [&_svg]:mt-0.5 [&_svg]:size-4 [&_svg]:shrink-0";

function leftOutLine(count: number): string {
  return count === 1
    ? "1 text with a problem is not in it. It stays kept here until it is right."
    : `${numberLabel(count)} texts with a problem are not in it. They stay kept here until they are right.`;
}

export function SavedDialog({
  saved,
  folder,
  onShow,
  onHowTo,
  onClose,
}: SavedDialogProps) {
  const [last, setLast] = useState(saved);
  if (saved !== null && saved !== last) setLast(saved);
  const shown = saved ?? last;

  return (
    <Dialog
      open={saved !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {shown && (
        <DialogContent
          className="max-w-[calc(100%-2rem)] sm:max-w-md"
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            if (event.target instanceof HTMLElement) event.target.focus();
          }}
        >
          <DialogHeader className="text-left">
            <DialogTitle>{shown.savedAs} saved</DialogTitle>
            <DialogDescription>
              {numberLabel(shown.translated)} of {numberLabel(shown.of)} texts
              are translated, {numberLabel(shown.fresh)} of them new since the
              build.
            </DialogDescription>
          </DialogHeader>
          <ul className="flex flex-col gap-1.5 text-[13px]">
            <li className={LINE}>
              <FileCheck className="text-muted-foreground" />
              The file passes the same check the repository runs.
            </li>
            {shown.leftOut > 0 && (
              <li className={LINE}>
                <TriangleAlert className="text-destructive" />
                {leftOutLine(shown.leftOut)}
              </li>
            )}
            <li className={LINE}>
              <GitPullRequest className="text-muted-foreground" />
              <span>
                Send it as a pull request that replaces{" "}
                <span className="font-mono text-xs">
                  {folder}/{shown.name}
                </span>
                , or attach it to an issue on GitHub.
              </span>
            </li>
          </ul>
          <DialogFooter className="flex-row flex-wrap justify-end">
            <Button variant="ghost" size="sm" onClick={onHowTo}>
              How to send it
            </Button>
            <Button variant="outline" size="sm" onClick={onShow}>
              Show in folder
            </Button>
            <Button size="sm" onClick={onClose}>
              Done
            </Button>
          </DialogFooter>
        </DialogContent>
      )}
    </Dialog>
  );
}
