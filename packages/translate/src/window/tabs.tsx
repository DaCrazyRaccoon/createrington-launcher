import type { ComponentProps } from "react";
import {
  cn,
  TabsContent,
  TabsList,
  TabsTrigger,
  Tabs as UntypedTabs,
} from "@createrington/ui";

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

export function TabBar({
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

export function Tab({
  className,
  ...props
}: ComponentProps<typeof TabsTrigger>) {
  return (
    <TabsTrigger
      className={cn(
        "hover:text-foreground data-[state=active]:border-primary h-full flex-none gap-1.5 rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none [:root:not([data-keyboard])_&]:focus-visible:ring-0 [:root:not([data-keyboard])_&]:focus-visible:outline-none",
        className,
      )}
      {...props}
    />
  );
}

export function TabPanel({
  className,
  ...props
}: ComponentProps<typeof TabsContent>) {
  return (
    <TabsContent
      className={cn("flex min-h-0 flex-1 flex-col outline-none", className)}
      {...props}
    />
  );
}
