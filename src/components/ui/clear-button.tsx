import type { ComponentProps } from "react";
import { Button, cn } from "@createrington/ui";
import { X } from "lucide-react";

interface ClearButtonProps extends Omit<
  ComponentProps<typeof Button>,
  "children"
> {
  label: string;
}

export function ClearButton({
  label,
  className,
  type = "button",
  ...props
}: ClearButtonProps) {
  return (
    <Button
      type={type}
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      className={cn(
        "text-muted-foreground hover:text-foreground hover:bg-transparent",
        className,
      )}
      {...props}
    >
      <X />
    </Button>
  );
}
