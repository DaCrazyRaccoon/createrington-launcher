import { Fragment } from "react";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { TypedRow } from "@/pages/settings/components/TypedRow";
import { HOOK_KEYS, HOOK_ROWS, HOOK_VARIABLES } from "@/lib/hooks";
import { textOwners, type Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { SettingBlock, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.hooks;

interface HooksRowsProps {
  form: SettingsForm;
  overrides: Overrides | null;
  playing: boolean;
  onOpenOptions: (instance: string) => void;
}

export function HooksRows({
  form,
  overrides,
  playing,
  onOpenOptions,
}: HooksRowsProps) {
  const values = form.draft.values;
  if (!values) return null;

  return (
    <>
      <SettingsSection title="Commands">
        {HOOK_ROWS.map(({ hook, example }) => (
          <TypedRow
            key={hook}
            setting={ROWS[hook]}
            example={example}
            text={HOOK_KEYS[hook].text}
            on={HOOK_KEYS[hook].on}
            values={values}
            owners={
              overrides ? textOwners(overrides[HOOK_KEYS[hook].text]) : null
            }
            form={form}
            disabled={playing}
            onOpenOptions={onOpenOptions}
          />
        ))}
      </SettingsSection>
      <SettingsSection title={ROWS.variables.name}>
        <SettingBlock setting={ROWS.variables} className="flex flex-col gap-3">
          <p className="text-muted-foreground max-w-[60ch] text-xs">
            {ROWS.variables.hint}
          </p>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
            {HOOK_VARIABLES.map(({ name, meaning }) => (
              <Fragment key={name}>
                <dt className="font-mono">{name}</dt>
                <dd className="text-muted-foreground">{meaning}</dd>
              </Fragment>
            ))}
          </dl>
        </SettingBlock>
      </SettingsSection>
    </>
  );
}
