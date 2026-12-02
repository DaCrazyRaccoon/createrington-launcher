import type { ComponentProps, ReactNode } from "react";
import { Button, cn } from "@createrington/ui";
import { i18n } from "@lingui/core";
import type { Setting } from "@/lib/settings-search";
import { Caption } from "@/components/ui/caption";

interface SettingActionProps extends Omit<
  ComponentProps<typeof Button>,
  "aria-label" | "size" | "variant"
> {
  label: string;
}

export function SettingAction({
  label,
  className,
  ...props
}: SettingActionProps) {
  return (
    <Button
      variant="outline"
      size="icon-sm"
      aria-label={label}
      className={cn("mb-1", className)}
      {...props}
    />
  );
}

interface SettingsSectionProps {
  title?: string;
  children: ReactNode;
}

export function SettingsSection({ title, children }: SettingsSectionProps) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4 first-of-type:border-t-0 first-of-type:pt-0">
      {title && <Caption as="h2">{title}</Caption>}
      {children}
    </section>
  );
}

type Named =
  { setting: Setting; name?: never } | { name: string; setting?: never };

type SettingTextProps = Named & {
  hint?: string;
  problem?: boolean;
};

export function SettingText({
  setting,
  name,
  hint = setting?.hint && i18n._(setting.hint),
  problem,
}: SettingTextProps) {
  return (
    <div>
      <p className="font-medium">{name ?? (setting && i18n._(setting.name))}</p>
      {hint && (
        <p
          className={cn(
            "text-xs",
            problem ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {hint}
        </p>
      )}
    </div>
  );
}

interface SettingBlockProps {
  setting: Setting;
  className?: string;
  children: ReactNode;
}

export function SettingBlock({
  setting,
  className,
  children,
}: SettingBlockProps) {
  return (
    <div data-setting={setting.id} className={cn("rounded-md", className)}>
      {children}
    </div>
  );
}

type SettingRowProps = SettingTextProps & {
  stacked?: boolean;
  children: ReactNode;
};

export function SettingRow({ stacked, children, ...text }: SettingRowProps) {
  return (
    <div
      data-setting={text.setting?.id}
      className={cn(
        "flex min-h-9 rounded-md",
        stacked ? "flex-col gap-2.5" : "items-center justify-between gap-4",
      )}
    >
      <SettingText {...text} />
      {children}
    </div>
  );
}
