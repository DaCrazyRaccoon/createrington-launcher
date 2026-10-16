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
        "group ring-offset-background focus:ring-ring text-foreground/70 hover:text-foreground shrink-0 rounded-xs transition-colors focus:ring-2 focus:ring-offset-2 focus:outline-hidden",
        className,
      )}
      onClick={onClick}
    >
      <X className="close-turn size-4 group-hover:[--close-turn:90deg]" />
    </button>
  );
}
