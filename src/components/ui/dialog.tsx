import type { ComponentProps } from "react";
import {
  AlertDialogContent as AlertContent,
  cn,
  DialogContent as Content,
} from "@createrington/ui";

const BELOW_TITLE_BAR =
  "top-[calc(50%+var(--title-bar-height)/2)] max-h-[calc(100%-var(--title-bar-height)-2rem)] outline-none";

const SIZES = {
  fit: "",
  reading: "flex h-[clamp(33.75rem,72vh,50rem)] flex-col gap-0 p-0",
  large:
    "flex h-[clamp(37.5rem,80vh,52rem)] w-[clamp(47.5rem,70vw,68rem)] flex-col gap-0 p-0 sm:max-w-[calc(100%-2rem)]",
} as const;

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
  size = "fit",
  onOpenAutoFocus,
  ...props
}: ComponentProps<typeof Content> & { size?: keyof typeof SIZES }) {
  return (
    <Content
      {...props}
      className={cn(BELOW_TITLE_BAR, SIZES[size], className)}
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
      className={cn(BELOW_TITLE_BAR, className)}
      onOpenAutoFocus={takingFocus(onOpenAutoFocus)}
    />
  );
}
