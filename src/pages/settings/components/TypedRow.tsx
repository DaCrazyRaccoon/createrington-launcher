import { Input, Switch } from "@createrington/ui";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { OverriddenRow } from "@/pages/settings/components/OverriddenRow";
import type { OwnValue } from "@/pages/settings/components/OwnValues";
import { problemOf } from "@/lib/draft";
import type { Setting } from "@/lib/settingsSearch";
import { useRevealFocus } from "@/hooks/use-reveal-focus";

interface TypedRowProps {
  setting: Setting;
  example: string;
  text: "extraFlags" | "environment" | "preLaunch" | "wrapper" | "postExit";
  on:
    | "extraFlagsOn"
    | "environmentOn"
    | "preLaunchOn"
    | "wrapperOn"
    | "postExitOn";
  values: SettingsValues;
  owners: OwnValue[] | null;
  form: SettingsForm;
  disabled: boolean;
  onOpenOptions: (instance: string) => void;
}

export function TypedRow({
  setting,
  example,
  text,
  on,
  values,
  owners,
  form,
  disabled,
  onOpenOptions,
}: TypedRowProps) {
  const { draft } = form;
  const { name } = setting;
  const problem = problemOf(draft.refusal, text);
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
      <Input
        ref={input}
        aria-label={name}
        aria-invalid={problem !== null || undefined}
        className="h-8 font-mono text-xs md:text-xs"
        placeholder={shown ? example : undefined}
        spellCheck={false}
        value={values[text]}
        disabled={disabled || !shown}
        onChange={(event) => draft.change({ [text]: event.target.value })}
      />
    </OverriddenRow>
  );
}
