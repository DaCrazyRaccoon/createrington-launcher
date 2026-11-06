import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { TypedRow } from "@/pages/modpack/options/components/TypedRow";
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
          name={name}
          hint={hint}
          example={example}
          launcherValue={settings[HOOK_KEYS[hook].launcher]}
          row={HOOK_KEYS[hook].text}
          text={HOOK_KEYS[hook].text}
          own={HOOK_KEYS[hook].own}
          form={form}
          disabled={disabled}
        />
      ))}
    </>
  );
}
