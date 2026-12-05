import { i18n } from "@lingui/core";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { TypedRow } from "@/pages/modpack/options/components/typed-row";
import { HOOK_KEYS, HOOK_ROWS, type HookSettings } from "@/lib/hooks";

interface HooksRowsProps {
  settings: HookSettings;
  form: OptionsForm;
  disabled: boolean;
}

export function HooksRows({ settings, form, disabled }: HooksRowsProps) {
  return (
    <>
      {HOOK_ROWS.map(({ hook, name, hint, example }) => (
        <TypedRow
          key={hook}
          name={i18n._(name)}
          hint={i18n._(hint)}
          example={example}
          launcherValue={settings[HOOK_KEYS[hook].launcher]}
          field={HOOK_KEYS[hook].field}
          form={form}
          disabled={disabled}
        />
      ))}
    </>
  );
}
