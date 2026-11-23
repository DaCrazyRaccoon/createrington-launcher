import { Switch } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import type { SettingsValues } from "@/lib/settingsForm";
import { OverriddenRow } from "@/pages/settings/components/OverriddenRow";
import type { OwnValue } from "@/pages/settings/components/OwnValues";
import { problemOf } from "@/lib/draft";
import { switchOf, type TypedField } from "@/lib/gameForm";
import type { Setting } from "@/lib/settingsSearch";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { TypedInput } from "@/components/typed-input";

interface TypedRowProps {
  setting: Setting;
  example: string;
  field: TypedField;
  values: SettingsValues;
  owners: OwnValue[] | null;
  form: SettingsForm;
  disabled: boolean;
  onOpenOptions: (instance: string) => void;
}

export function TypedRow({
  setting,
  example,
  field,
  values,
  owners,
  form,
  disabled,
  onOpenOptions,
}: TypedRowProps) {
  const { draft } = form;
  const { name } = setting;
  const problem = problemOf(draft.refusal, field);
  const on = switchOf(field);
  const shown = values[on];
  const [input, reveal] = useRevealFocus(shown);

  return (
    <OverriddenRow
      setting={setting}
      hint={problem ?? undefined}
      problem={problem !== null}
      owners={owners}
      onOpenOptions={onOpenOptions}
      control={
        <Switch
          checked={shown}
          disabled={disabled}
          className="disabled:cursor-default"
          aria-label={`${name} on`}
          onCheckedChange={(next) => {
            reveal(next);
            draft.change({ [on]: next });
          }}
        />
      }
    >
      <TypedInput
        ref={input}
        name={name}
        example={example}
        value={values[field]}
        on={shown}
        disabled={disabled}
        problem={problem !== null}
        onChange={(text) => draft.change({ [field]: text })}
      />
    </OverriddenRow>
  );
}
