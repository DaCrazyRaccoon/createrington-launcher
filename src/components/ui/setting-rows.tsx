import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import { Caption } from "@/components/ui/caption";

interface SettingsSectionProps {
  title: string;
  children: ReactNode;
}

export function SettingsSection({ title, children }: SettingsSectionProps) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4 first-of-type:border-t-0 first-of-type:pt-0">
      <Caption as="h2">{title}</Caption>
      {children}
    </section>
  );
}

interface SettingTextProps {
  name: string;
  hint?: string;
  problem?: boolean;
}

export function SettingText({ name, hint, problem }: SettingTextProps) {
  return (
    <div>
      <p className="font-medium">{name}</p>
      {hint && (
        <p
          className={cn(
            "max-w-[46ch] text-xs",
            problem ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {hint}
        </p>
      )}
    </div>
  );
}

interface SettingRowProps extends SettingTextProps {
  stacked?: boolean;
  children: ReactNode;
}

export function SettingRow({ name, hint, stacked, children }: SettingRowProps) {
  return (
    <div
      className={cn(
        "flex min-h-9",
        stacked ? "flex-col gap-2.5" : "items-center justify-between gap-4",
      )}
    >
      <SettingText name={name} hint={hint} />
      {children}
    </div>
  );
}
