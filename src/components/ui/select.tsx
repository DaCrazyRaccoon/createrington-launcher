import type { ComponentProps } from "react";
import { Select as UntypedSelect } from "@createrington/ui";

interface SelectProps<T extends string> extends Omit<
  ComponentProps<typeof UntypedSelect>,
  "value" | "defaultValue" | "onValueChange"
> {
  value: T;
  onValueChange?: (value: T) => void;
}

export function Select<T extends string>({
  onValueChange,
  ...props
}: SelectProps<T>) {
  return (
    <UntypedSelect
      onValueChange={onValueChange as ((value: string) => void) | undefined}
      {...props}
    />
  );
}
