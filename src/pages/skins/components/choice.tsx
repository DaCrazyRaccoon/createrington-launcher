import { cn } from "@createrington/ui";

export interface ChoiceOption<T extends string> {
  value: T;
  label: string;
}

interface ChoiceProps<T extends string> {
  label: string;
  options: ChoiceOption<T>[];
  value: T;
  className?: string;
  onChange: (value: T) => void;
}

export function Choice<T extends string>({
  label,
  options,
  value,
  className,
  onChange,
}: ChoiceProps<T>) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={cn(
        "border-input grid shrink-0 overflow-hidden rounded-lg border",
        className,
      )}
    >
      {options.map((option, index) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={value === option.value}
          className={cn(
            "text-muted-foreground focus-ring-inset h-[30px] text-[13px] outline-none hover:bg-hover",
            index > 0 && "border-input border-l",
            value === option.value &&
              "bg-selected text-foreground hover:bg-selected",
          )}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
