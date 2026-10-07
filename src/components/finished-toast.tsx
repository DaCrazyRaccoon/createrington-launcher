import { Button } from "@createrington/ui";
import { CircleCheck, X } from "lucide-react";

interface FinishedToastProps {
  title: string;
  description: string;
  onPlay?: () => void;
  onClose: () => void;
}

export function FinishedToast({
  title,
  description,
  onPlay,
  onClose,
}: FinishedToastProps) {
  return (
    <div className="bg-card border-border flex w-89 items-center gap-3 rounded-lg border py-2.5 pr-2 pl-3.5 text-sm shadow-lg">
      <CircleCheck className="text-success size-[18px] shrink-0" />
      <div className="min-w-0 flex-1 leading-tight">
        <p className="truncate font-semibold">{title}</p>
        <p className="text-muted-foreground truncate text-xs">{description}</p>
      </div>
      {onPlay && (
        <Button variant="outline" size="sm" className="mb-1" onClick={onPlay}>
          Play
        </Button>
      )}
      <button
        type="button"
        aria-label="Close"
        className="text-muted-foreground hover:text-foreground grid size-7 shrink-0 place-items-center rounded-md hover:bg-white/8 [&_svg]:size-4"
        onClick={onClose}
      >
        <X />
      </button>
    </div>
  );
}
