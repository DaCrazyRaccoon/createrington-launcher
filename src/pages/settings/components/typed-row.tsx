import { Switch } from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { OverriddenRow } from "@/pages/settings/components/overridden-row";
import type { OwnValue } from "@/pages/settings/components/own-values";
import { problemOf } from "@/lib/draft";
import { switchOf, type TypedField } from "@/lib/game-form";
import type { Setting } from "@/lib/settings-search";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { TypedInput } from "@/components/typed-input";

const SWITCH_NAMES: Record<TypedField, MessageDescriptor> = {
  extraFlags: msg`Java arguments on`,
  environment: msg`Environment variables on`,
  preLaunch: msg`Pre-launch command on`,
  wrapper: msg`Wrapper command on`,
  postExit: msg`Post-exit command on`,
};

interface TypedRowProps {
  setting: Setting;
  example: string;
  field: TypedField;
  owners: OwnValue[] | null;
}

export function TypedRow({ setting, example, field, owners }: TypedRowProps) {
  const { form, playing } = useSettings();
  const { draft } = form;
  const name = i18n._(setting.name);
  const problem = problemOf(draft.refusal, field);
  const on = switchOf(field);
  const shown = draft.values?.[on] === true;
  const [input, reveal] = useRevealFocus(shown);

  return (
    <OverriddenRow
      setting={setting}
      hint={problem ?? undefined}
      problem={problem !== null}
      owners={owners}
      control={
        <Switch
          checked={shown}
          disabled={playing}
          className="disabled:cursor-default"
          aria-label={i18n._(SWITCH_NAMES[field])}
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
        value={draft.values?.[field] ?? ""}
        on={shown}
        disabled={playing}
        problem={problem !== null}
        onChange={(text) => draft.change({ [field]: text })}
      />
    </OverriddenRow>
  );
}
