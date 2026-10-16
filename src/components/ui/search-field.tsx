import { useRef } from "react";
import { Button, cn, Input } from "@createrington/ui";
import { Search, X } from "lucide-react";

interface SearchFieldProps {
  value: string;
  label: string;
  className?: string;
  autoFocus?: boolean;
  onChange: (value: string) => void;
}

export function SearchField({
  value,
  label,
  className,
  autoFocus,
  onChange,
}: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null);

  return (
    <div className={cn("relative", className)}>
      <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
      <Input
        ref={input}
        value={value}
        placeholder="Search"
        aria-label={label}
        autoFocus={autoFocus}
        className="h-8 w-full pr-8 pl-8"
        onChange={(event) => onChange(event.target.value)}
      />
      {value && (
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          aria-label="Clear search"
          className="text-muted-foreground hover:text-foreground absolute top-1/2 right-1 -translate-y-1/2 hover:bg-transparent dark:hover:bg-transparent"
          onClick={() => {
            onChange("");
            input.current?.focus();
          }}
        >
          <X />
        </Button>
      )}
    </div>
  );
}
