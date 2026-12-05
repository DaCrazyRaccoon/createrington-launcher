import type { ReactNode } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import {
  OwnValues,
  type OwnValue,
} from "@/pages/settings/components/own-values";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { Setting } from "@/lib/settings-search";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

const OWNERS_LABELS: Partial<Record<string, MessageDescriptor>> = {
  "game.memory": msg`Instances with their own memory allocation`,
  "game.java": msg`Instances with their own Java runtime`,
  "game.flags": msg`Instances with their own Java arguments`,
  "game.environment": msg`Instances with their own environment variables`,
  "game.windowSize": msg`Instances with their own window size`,
  "game.fullscreen": msg`Instances with their own fullscreen setting`,
  "game.backups": msg`Instances with their own setting for backing up worlds`,
  "game.backupsKept": msg`Instances with their own number of kept backups`,
  "hooks.pre-launch": msg`Instances with their own pre-launch command`,
  "hooks.wrapper": msg`Instances with their own wrapper command`,
  "hooks.post-exit": msg`Instances with their own post-exit command`,
};

function ownersLabelOf(setting: Setting): string {
  return i18n._(OWNERS_LABELS[setting.id] ?? setting.name);
}

interface OverriddenRowProps {
  setting: Setting;
  hint?: string;
  problem?: boolean;
  owners: OwnValue[] | null;
  control?: ReactNode;
  children?: ReactNode;
}

export function OverriddenRow({
  setting,
  hint,
  problem,
  owners,
  control,
  children,
}: OverriddenRowProps) {
  const { onOpenOptions } = useSettings();

  return (
    <SettingBlock setting={setting} className="flex flex-col">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <SettingText setting={setting} hint={hint} problem={problem} />
        {control}
      </div>
      <OwnValues
        label={ownersLabelOf(setting)}
        owners={owners}
        onOpen={onOpenOptions}
      />
      {children && <div className="mt-2">{children}</div>}
    </SettingBlock>
  );
}
