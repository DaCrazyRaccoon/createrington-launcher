import type { ReactNode } from "react";
import { cn } from "@createrington/ui";

interface SettingsSectionProps {
  title: string;
  children: ReactNode;
}

export function SettingsSection({ title, children }: SettingsSectionProps) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4 first-of-type:border-t-0 first-of-type:pt-0">
      <h2 className="text-muted-foreground text-xs font-semibold tracking-wider uppercase">
        {title}
      </h2>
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
  children: ReactNode;
}

export function SettingRow({ name, hint, children }: SettingRowProps) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-4">
      <SettingText name={name} hint={hint} />
      {children}
    </div>
  );
}
