import { Fragment } from "react";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { TypedRow } from "@/pages/settings/components/TypedRow";
import { HOOK_KEYS, HOOK_ROWS, HOOK_VARIABLES } from "@/lib/hooks";
import { textOwners, type Overrides } from "@/lib/settings";
import { SettingsSection } from "@/components/ui/setting-rows";

const WHERE =
  "Commands run in the modpack's folder, without a shell: a program and its arguments. They can use these variables, which they also get in their environment.";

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
        {HOOK_ROWS.map(({ hook, name, hint, example }) => (
          <TypedRow
            key={hook}
            name={name}
            hint={hint}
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
      <SettingsSection title="Variables">
        <p className="text-muted-foreground max-w-[60ch] text-xs">{WHERE}</p>
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
          {HOOK_VARIABLES.map(({ name, meaning }) => (
            <Fragment key={name}>
              <dt className="font-mono">{name}</dt>
              <dd className="text-muted-foreground">{meaning}</dd>
            </Fragment>
          ))}
        </dl>
      </SettingsSection>
    </>
  );
}
