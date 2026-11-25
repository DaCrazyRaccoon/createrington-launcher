import { Button } from "@createrington/ui";
import { ToastCard, type ToastTone } from "@/components/toasts/toast-card";

export interface ToastAction {
  label: string;
  onClick: () => void;
}

interface FinishedToastProps {
  title: string;
  description: string;
  detail?: string;
  action?: ToastAction;
  tone?: ToastTone;
  onClose: () => void;
}

export function FinishedToast({
  title,
  description,
  detail,
  action,
  tone = "success",
  onClose,
}: FinishedToastProps) {
  return (
    <ToastCard tone={tone} onClose={onClose}>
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
    </ToastCard>
  );
}
