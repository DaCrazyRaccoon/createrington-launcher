import { Button } from "@createrington/ui";
import { CircleCheck, X } from "lucide-react";

interface FinishedToastProps {
  title: string;
  description: string;
  detail?: string;
  onPlay?: () => void;
  onClose: () => void;
}

export function FinishedToast({
  title,
  description,
  detail,
  onPlay,
  onClose,
}: FinishedToastProps) {
  return (
    <div className="bg-card border-border flex w-89 items-center gap-3 rounded-lg border py-2.5 pr-2 pl-3.5 text-sm shadow-lg">
      <CircleCheck className="text-success size-[18px] shrink-0" />
      <div className="min-w-0 flex-1 leading-tight">
        <p className="truncate font-semibold">{title}</p>
        <p className="text-muted-foreground truncate text-xs">{description}</p>
        {detail && <p className="text-primary truncate text-xs">{detail}</p>}
      </div>
      {onPlay && (
        <Button variant="outline" size="sm" className="mb-1" onClick={onPlay}>
          Play
        </Button>
      )}
      <button
        type="button"
        aria-label="Close"
        className="group ring-offset-background focus:ring-ring mr-1.5 shrink-0 rounded-xs opacity-70 transition-opacity hover:opacity-100 focus:ring-2 focus:ring-offset-2 focus:outline-hidden"
        onClick={onClose}
      >
        <X className="size-4 transition-transform duration-300 group-hover:rotate-90" />
      </button>
    </div>
  );
}
