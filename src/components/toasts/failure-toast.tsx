import { Button } from "@createrington/ui";
import type { ToastAction } from "@/components/toasts/finished-toast";
import { ToastCard } from "@/components/toasts/toast-card";

interface FailureToastProps {
  message: string;
  action?: ToastAction;
  onClose: () => void;
}

export function FailureToast({ message, action, onClose }: FailureToastProps) {
  return (
    <ToastCard tone="destructive" onClose={onClose}>
      <p className="keep-descenders min-w-0 flex-1 leading-tight font-semibold break-words">
        {message}
      </p>
      {action && (
        <Button
          variant="outline"
          size="sm"
          className="mb-1 shrink-0"
          onClick={action.onClick}
        >
          {action.label}
        </Button>
      )}
    </ToastCard>
  );
}
