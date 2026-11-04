import { ToastCard } from "@/components/ui/toast-card";

interface FailureToastProps {
  message: string;
  onClose: () => void;
}

export function FailureToast({ message, onClose }: FailureToastProps) {
  return (
    <ToastCard tone="destructive" onClose={onClose}>
      <p className="keep-descenders min-w-0 flex-1 leading-tight font-semibold break-words">
        {message}
      </p>
    </ToastCard>
  );
}
