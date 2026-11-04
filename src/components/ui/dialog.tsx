import type { ComponentProps } from "react";
import {
  AlertDialogContent as AlertContent,
  cn,
  DialogContent as Content,
  DialogHeader,
} from "@createrington/ui";

const BELOW_TITLE_BAR =
  "top-[calc(50%+var(--title-bar-height)/2)] max-h-[calc(100%-var(--title-bar-height)-2rem)] outline-none";

const DIALOG_TOP = "border-border shrink-0 border-b pr-12 pl-5 text-left";
const DIALOG_TOP_ROW = "h-13 flex-row items-center gap-0";
const DIALOG_TOP_STACKED = "gap-1.5 py-4";

const DIALOG_BOTTOM =
  "border-border flex h-12 shrink-0 items-center gap-1 border-t py-2 pr-3 pl-5";
const DIALOG_NOTICE =
  "border-border flex shrink-0 justify-end border-t px-5 py-3";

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

interface DialogTopProps extends ComponentProps<typeof DialogHeader> {
  stacked?: boolean;
}

export function DialogTop({ stacked, className, ...props }: DialogTopProps) {
  return (
    <DialogHeader
      className={cn(
        DIALOG_TOP,
        stacked ? DIALOG_TOP_STACKED : DIALOG_TOP_ROW,
        className,
      )}
      {...props}
    />
  );
}

export function DialogBottom({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn(DIALOG_BOTTOM, className)} {...props} />;
}

export function DialogNotice({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn(DIALOG_NOTICE, className)} {...props} />;
}
