import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  cn,
  Input,
  Label,
  RadioGroup,
  RadioGroupItem,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { fileNameProblem } from "@/lib/schematics";
import { AlertDialogContent } from "@/components/ui/dialog";

interface SaveSchematicDialogProps {
  open: boolean;
  file: string;
  suggestion: string;
  summary: string;
  taken: Set<string>;
  busy: boolean;
  onClose: () => void;
  onSave: (name: string | null) => void;
}

type Where = "new" | "overwrite";

const TAKEN = "A schematic with this name already exists.";

export function SaveSchematicDialog({
  open,
  file,
  suggestion,
  summary,
  taken,
  busy,
  onClose,
  onSave,
}: SaveSchematicDialogProps) {
  const shownFile = useLastShown(file, open);
  const shownSummary = useLastShown(summary, open);
  const [where, setWhere] = useState<Where>("new");
  const [name, setName] = useState(suggestion);
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setWhere("new");
      setName(suggestion);
    }
  }
  const problem =
    where === "new"
      ? (fileNameProblem(name) ?? (taken.has(name.trim()) ? TAKEN : null))
      : null;
  const savable = !busy && problem === null;

  function save() {
    if (!savable) return;
    onSave(where === "new" ? name.trim() : null);
  }

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Save the schematic</AlertDialogTitle>
          <AlertDialogDescription>{shownSummary}</AlertDialogDescription>
        </AlertDialogHeader>
        <RadioGroup
          aria-label="Where to save"
          className="flex flex-col gap-2"
          value={where}
          onValueChange={(value) => setWhere(value as Where)}
        >
          <Label
            htmlFor="save-new"
            className={cn(
              "flex items-start gap-3 rounded-lg border p-3 font-normal",
              where === "new"
                ? "border-primary/60 bg-primary/5"
                : "border-border",
            )}
          >
            <RadioGroupItem id="save-new" value="new" className="mt-0.5" />
            <span className="flex flex-col gap-0.5">
              <span className="text-sm font-medium">
                Save as a new schematic
              </span>
              <span className="text-muted-foreground text-[13px]">
                Next to {shownFile}, which stays as it is.
              </span>
            </span>
          </Label>
          <Label
            htmlFor="save-overwrite"
            className={cn(
              "flex items-start gap-3 rounded-lg border p-3 font-normal",
              where === "overwrite"
                ? "border-primary/60 bg-primary/5"
                : "border-border",
            )}
          >
            <RadioGroupItem
              id="save-overwrite"
              value="overwrite"
              className="mt-0.5"
            />
            <span className="flex flex-col gap-0.5">
              <span className="text-sm font-medium">Overwrite {shownFile}</span>
              <span className="text-muted-foreground text-[13px]">
                The original file is replaced.
              </span>
            </span>
          </Label>
        </RadioGroup>
        <div
          className={cn(
            "grid gap-1.5 transition-opacity",
            where !== "new" && "opacity-50",
          )}
        >
          <Label htmlFor="save-name">Name</Label>
          <div className="relative">
            <Input
              id="save-name"
              value={name}
              autoFocus
              disabled={where !== "new"}
              aria-invalid={problem !== null || undefined}
              className="pr-12"
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  save();
                }
              }}
            />
            <span className="text-muted-foreground pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-sm">
              .nbt
            </span>
          </div>
          <p
            className={cn(
              "text-destructive h-4 text-xs",
              problem === null && "invisible",
            )}
          >
            {problem}
          </p>
        </div>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={busy}>Cancel</AlertDialogCancel>
          <AlertDialogAction
            tone={where === "new" ? undefined : "destructive"}
            disabled={!savable}
            onClick={(event) => {
              event.preventDefault();
              save();
            }}
          >
            {where === "new" ? "Save" : "Overwrite"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
