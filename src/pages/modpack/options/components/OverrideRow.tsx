import type { ReactNode } from "react";
import { TabsList } from "@createrington/ui";
import { t } from "@lingui/core/macro";
import { SettingText } from "@/components/ui/setting-rows";
import { SegmentTab, Tabs } from "@/components/ui/tabs";

const LAUNCHER = "launcher";
const CUSTOM = "custom";

interface OverrideRowProps {
  name: string;
  hint: string;
  problem?: boolean;
  own: boolean;
  disabled: boolean;
  onChoose: (own: boolean) => void;
  children: ReactNode;
}

export function OverrideRow({
  name,
  hint,
  problem,
  own,
  disabled,
  onChoose,
  children,
}: OverrideRowProps) {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <SettingText name={name} hint={hint} problem={problem} />
        <Tabs
          value={own ? CUSTOM : LAUNCHER}
          className="contents"
          onValueChange={(next) => onChoose(next === CUSTOM)}
        >
          <TabsList aria-label={name} className="h-8 shrink-0 p-0.5">
            <SegmentTab value={LAUNCHER} disabled={disabled}>
              {t({
                message: "Launcher",
                context: "Instance setting source",
                comment: "Takes the value from the launcher settings",
              })}
            </SegmentTab>
            <SegmentTab value={CUSTOM} disabled={disabled}>
              {t({
                message: "Custom",
                context: "Instance setting source",
                comment: "The instance sets a value of its own",
              })}
            </SegmentTab>
          </TabsList>
        </Tabs>
      </div>
      <div className="flex min-h-8 items-center">{children}</div>
    </div>
  );
}
