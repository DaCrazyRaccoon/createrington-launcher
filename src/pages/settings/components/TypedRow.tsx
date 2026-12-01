import { Switch } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { useSettings } from "@/pages/settings/hooks/use-settings";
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
        value={draft.values?.[field] ?? ""}
        on={shown}
        disabled={playing}
        problem={problem !== null}
        onChange={(text) => draft.change({ [field]: text })}
      />
    </OverriddenRow>
  );
}
