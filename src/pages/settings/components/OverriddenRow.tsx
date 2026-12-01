import type { ReactNode } from "react";
import { i18n } from "@lingui/core";
import {
  OwnValues,
  type OwnValue,
} from "@/pages/settings/components/OwnValues";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { Setting } from "@/lib/settingsSearch";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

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
        name={i18n._(setting.name)}
        owners={owners}
        onOpen={onOpenOptions}
      />
      {children && <div className="mt-2">{children}</div>}
    </SettingBlock>
  );
}
