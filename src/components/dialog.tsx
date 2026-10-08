import type { ComponentProps } from "react";
import {
  AlertDialogContent as AlertContent,
  cn,
  DialogContent as Content,
} from "@createrington/ui";

function takingFocus(given?: (event: Event) => void) {
  return (event: Event) => {
    given?.(event);
    if (event.defaultPrevented) return;
    event.preventDefault();
    if (event.target instanceof HTMLElement) event.target.focus();
  };
}

export function DialogContent({
  className,
  onOpenAutoFocus,
  ...props
}: ComponentProps<typeof Content>) {
  return (
    <Content
      {...props}
      className={cn("outline-none", className)}
      onOpenAutoFocus={takingFocus(onOpenAutoFocus)}
    />
  );
}

export function AlertDialogContent({
  className,
  onOpenAutoFocus,
  ...props
}: ComponentProps<typeof AlertContent>) {
  return (
    <AlertContent
      {...props}
      className={cn("outline-none", className)}
      onOpenAutoFocus={takingFocus(onOpenAutoFocus)}
    />
  );
}
