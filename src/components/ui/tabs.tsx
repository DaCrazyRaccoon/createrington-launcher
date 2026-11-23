import type { ComponentProps } from "react";
import {
  cn,
  TabsList,
  TabsTrigger,
  Tabs as UntypedTabs,
} from "@createrington/ui";
import { NAV_ITEM } from "@/components/ui/nav-item";

interface TabsProps<T extends string> extends Omit<
  ComponentProps<typeof UntypedTabs>,
  "value" | "defaultValue" | "onValueChange"
> {
  value: T;
  onValueChange: (value: T) => void;
}

export function Tabs<T extends string>({
  onValueChange,
  ...props
}: TabsProps<T>) {
  return (
    <UntypedTabs
      onValueChange={onValueChange as (value: string) => void}
      {...props}
    />
  );
}

const POINTER_FOCUS =
  "[:root:not([data-keyboard])_&]:focus-visible:ring-0 [:root:not([data-keyboard])_&]:focus-visible:outline-none";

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
        NAV_ITEM,
        "flex-none justify-start data-[state=active]:bg-selected data-[state=active]:text-foreground data-[state=active]:shadow-none data-[state=active]:hover:bg-selected",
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
