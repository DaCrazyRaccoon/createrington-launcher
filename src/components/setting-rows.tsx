import type { ReactNode } from "react";

interface SettingsSectionProps {
  title: string;
  children: ReactNode;
}

export function SettingsSection({ title, children }: SettingsSectionProps) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4 first:border-t-0 first:pt-0">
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
}

export function SettingText({ name, hint }: SettingTextProps) {
  return (
    <div>
      <p className="font-medium">{name}</p>
      {hint && (
        <p className="text-muted-foreground max-w-[46ch] text-xs">{hint}</p>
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
