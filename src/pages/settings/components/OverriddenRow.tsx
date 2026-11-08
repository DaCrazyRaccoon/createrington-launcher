import type { ReactNode } from "react";
import {
  OwnValues,
  type OwnValue,
} from "@/pages/settings/components/OwnValues";
import type { Setting } from "@/lib/settingsSearch";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

interface OverriddenRowProps {
  setting: Setting;
  hint?: string;
  problem?: boolean;
  owners: OwnValue[] | null;
  control?: ReactNode;
  children?: ReactNode;
  onOpenOptions: (instance: string) => void;
}

export function OverriddenRow({
  setting,
  hint,
  problem,
  owners,
  control,
  children,
  onOpenOptions,
}: OverriddenRowProps) {
  return (
    <SettingBlock setting={setting} className="flex flex-col">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <SettingText setting={setting} hint={hint} problem={problem} />
        {control}
      </div>
      <OwnValues name={setting.name} owners={owners} onOpen={onOpenOptions} />
      {children && <div className="mt-2">{children}</div>}
    </SettingBlock>
  );
}
