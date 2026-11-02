import type { ComponentProps } from "react";
import { cn, TabsList, TabsTrigger } from "@createrington/ui";

const POINTER_FOCUS =
  "[:root:not([data-keyboard])_&]:focus-visible:ring-0 [:root:not([data-keyboard])_&]:focus-visible:outline-none";

function markKeyboard(event: KeyboardEvent) {
  if (event.key === "Tab" || event.key.startsWith("Arrow")) {
    document.documentElement.dataset.keyboard = "";
  }
}

document.addEventListener("keydown", markKeyboard, true);
document.addEventListener(
  "pointerdown",
  () => delete document.documentElement.dataset.keyboard,
  true,
);

export function UnderlineTabsList({
  className,
  ...props
}: ComponentProps<typeof TabsList>) {
  return (
    <TabsList
      className={cn("h-full gap-5 rounded-none bg-transparent p-0", className)}
      {...props}
    />
  );
}

export function UnderlineTab({
  className,
  ...props
}: ComponentProps<typeof TabsTrigger>) {
  return (
    <TabsTrigger
      className={cn(
        "hover:text-foreground data-[state=active]:border-primary h-full gap-1.5 rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none",
        POINTER_FOCUS,
        className,
      )}
      {...props}
    />
  );
}

export function SideTabsList({
  className,
  ...props
}: ComponentProps<typeof TabsList>) {
  return (
    <TabsList
      className={cn(
        "h-auto w-full flex-col items-stretch gap-0.5 rounded-none bg-transparent p-0",
        className,
      )}
      {...props}
    />
  );
}

export function SideTab({
  className,
  ...props
}: ComponentProps<typeof TabsTrigger>) {
  return (
    <TabsTrigger
      className={cn(
        "text-muted-foreground hover:text-foreground data-[state=active]:bg-secondary data-[state=active]:hover:bg-secondary h-9 flex-none justify-start gap-2.5 px-2.5 text-[13.5px] font-medium hover:bg-white/5 data-[state=active]:shadow-none [&_svg:not([class*='size-'])]:size-4.5",
        POINTER_FOCUS,
        className,
      )}
      {...props}
    />
  );
}

export function SegmentTab({
  className,
  ...props
}: ComponentProps<typeof TabsTrigger>) {
  return (
    <TabsTrigger
      className={cn("h-7 gap-1.5 px-2.5 text-[13px]", POINTER_FOCUS, className)}
      {...props}
    />
  );
}
