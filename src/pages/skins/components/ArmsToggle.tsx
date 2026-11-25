import { cn } from "@createrington/ui";
import type { SkinVariant } from "@/lib/skins";

const ARMS: { variant: SkinVariant; label: string }[] = [
  { variant: "classic", label: "Classic arms" },
  { variant: "slim", label: "Slim arms" },
];

interface ArmsToggleProps {
  variant: SkinVariant;
  onChange: (variant: SkinVariant) => void;
}

export function ArmsToggle({ variant, onChange }: ArmsToggleProps) {
  return (
    <div
      role="radiogroup"
      aria-label="Arms"
      className="border-input grid shrink-0 grid-cols-2 overflow-hidden rounded-lg border"
    >
      {ARMS.map(({ variant: arms, label }, index) => (
        <button
          key={arms}
          type="button"
          role="radio"
          aria-checked={variant === arms}
          className={cn(
            "text-muted-foreground focus-ring-inset h-[30px] text-[13px] outline-none hover:bg-hover",
            index > 0 && "border-input border-l",
            variant === arms && "bg-selected text-foreground hover:bg-selected",
          )}
          onClick={() => onChange(arms)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
