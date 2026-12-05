import { useRef } from "react";
import { t } from "@lingui/core/macro";
import { cn, Input } from "@createrington/ui";
import { Search } from "lucide-react";
import { ClearButton } from "@/components/ui/clear-button";

interface SearchFieldProps {
  value: string;
  label: string;
  placeholder?: string;
  className?: string;
  inputClassName?: string;
  autoFocus?: boolean;
  disabled?: boolean;
  onChange: (value: string) => void;
  onSubmit?: () => void;
}

export function SearchField({
  value,
  label,
  placeholder = t`Search`,
  className,
  inputClassName,
  autoFocus,
  disabled,
  onChange,
  onSubmit,
}: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null);

  return (
    <div className={cn("relative", className)}>
      <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
      <Input
        ref={input}
        value={value}
        placeholder={placeholder}
        aria-label={label}
        autoFocus={autoFocus}
        disabled={disabled}
        className={cn("h-8 w-full pr-8 pl-8", inputClassName)}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={
          onSubmit &&
          ((event) => {
            if (event.key === "Enter") onSubmit();
          })
        }
      />
      {value && !disabled && (
        <ClearButton
          label={t`Clear search`}
          className="absolute top-1/2 right-1 -translate-y-1/2"
          onClick={() => {
            onChange("");
            input.current?.focus();
          }}
        />
      )}
    </div>
  );
}
