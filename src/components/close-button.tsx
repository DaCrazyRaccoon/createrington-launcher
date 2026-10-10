import { cn } from "@createrington/ui";
import { X } from "lucide-react";

interface CloseButtonProps {
  label: string;
  className?: string;
  onClick: () => void;
}

export function CloseButton({ label, className, onClick }: CloseButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      className={cn(
        "group ring-offset-background focus:ring-ring shrink-0 rounded-xs opacity-70 transition-opacity hover:opacity-100 focus:ring-2 focus:ring-offset-2 focus:outline-hidden",
        className,
      )}
      onClick={onClick}
    >
      <X className="size-4 transition-transform duration-300 will-change-transform group-hover:rotate-90" />
    </button>
  );
}
