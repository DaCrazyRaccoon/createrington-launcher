import { CircleX } from "lucide-react";
import { CloseButton } from "@/components/ui/close-button";

interface FailureToastProps {
  message: string;
  onClose: () => void;
}

export function FailureToast({ message, onClose }: FailureToastProps) {
  return (
    <div className="bg-card border-border flex w-89 items-center gap-3 rounded-lg border py-2.5 pr-2 pl-3.5 text-sm shadow-lg">
      <CircleX className="text-destructive size-[18px] shrink-0" />
      <p className="keep-descenders min-w-0 flex-1 leading-tight font-semibold break-words">
        {message}
      </p>
      <CloseButton label="Close" className="mr-1.5" onClick={onClose} />
    </div>
  );
}
