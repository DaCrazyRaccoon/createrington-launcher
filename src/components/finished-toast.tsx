import { Button } from "@createrington/ui";
import { CircleCheck } from "lucide-react";
import { CloseButton } from "@/components/ui/close-button";

export interface ToastAction {
  label: string;
  onClick: () => void;
}

interface FinishedToastProps {
  title: string;
  description: string;
  detail?: string;
  action?: ToastAction;
  onClose: () => void;
}

export function FinishedToast({
  title,
  description,
  detail,
  action,
  onClose,
}: FinishedToastProps) {
  return (
    <div className="bg-card border-border flex w-89 items-center gap-3 rounded-lg border py-2.5 pr-2 pl-3.5 text-sm shadow-lg">
      <CircleCheck className="text-success size-[18px] shrink-0" />
      <div className="min-w-0 flex-1 leading-tight">
        <p className="keep-descenders font-semibold break-words">{title}</p>
        <p className="text-muted-foreground text-xs break-words">
          {description}
        </p>
        {detail && <p className="text-primary text-xs break-words">{detail}</p>}
      </div>
      {action && (
        <Button
          variant="outline"
          size="sm"
          className="mb-1"
          onClick={action.onClick}
        >
          {action.label}
        </Button>
      )}
      <CloseButton label="Close" className="mr-1.5" onClick={onClose} />
    </div>
  );
}
