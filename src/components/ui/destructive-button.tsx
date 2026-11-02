import type { ComponentProps } from "react";
import { Button, cn } from "@createrington/ui";

type DestructiveButtonProps = Omit<ComponentProps<typeof Button>, "variant">;

export function DestructiveButton({
  className,
  ...props
}: DestructiveButtonProps) {
  return (
    <Button
      variant="outline"
      className={cn("text-destructive hover:text-destructive", className)}
      {...props}
    />
  );
}
