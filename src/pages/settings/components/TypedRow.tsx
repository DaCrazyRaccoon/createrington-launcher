import { Input, Switch } from "@createrington/ui";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import {
  OwnValues,
  type OwnValue,
} from "@/pages/settings/components/OwnValues";
import type { Setting } from "@/lib/settingsSearch";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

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
  const problem = draft.refusal?.field === text ? draft.refusal.message : null;
  const shown = values[on];
  const [input, reveal] = useRevealFocus(shown);

  return (
    <SettingBlock setting={setting} className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <div>
          <SettingText
            setting={setting}
            hint={problem ?? undefined}
            problem={problem !== null}
          />
          <OwnValues name={name} owners={owners} onOpen={onOpenOptions} />
        </div>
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
      </div>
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
    </SettingBlock>
  );
}
