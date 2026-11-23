import type { Ref } from "react";
import { Input } from "@createrington/ui";

interface TypedInputProps {
  ref?: Ref<HTMLInputElement>;
  name: string;
  example: string;
  value: string;
  on: boolean;
  disabled: boolean;
  problem: boolean;
  onChange: (text: string) => void;
}

export function TypedInput({
  ref,
  name,
  example,
  value,
  on,
  disabled,
  problem,
  onChange,
}: TypedInputProps) {
  return (
    <Input
      ref={ref}
      aria-label={name}
      aria-invalid={problem || undefined}
      className="h-8 font-mono text-xs md:text-xs"
      placeholder={on ? example : undefined}
      spellCheck={false}
      value={value}
      disabled={disabled || !on}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}
