import { Fragment } from "react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { TypedRow } from "@/pages/settings/components/typed-row";
import { HOOK_KEYS, HOOK_ROWS, HOOK_VARIABLES } from "@/lib/hooks";
import { ownersOf, typedText } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { SettingBlock, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.hooks;

export function HooksRows() {
  const { form, overrides } = useSettings();
  if (!form.draft.values) return null;

  return (
    <>
      <SettingsSection title={t`Commands`}>
        {HOOK_ROWS.map(({ hook, example }) => (
          <TypedRow
            key={hook}
            setting={ROWS[hook]}
            example={example}
            field={HOOK_KEYS[hook].field}
            owners={ownersOf(overrides?.[HOOK_KEYS[hook].field], typedText)}
          />
        ))}
      </SettingsSection>
      <SettingsSection title={i18n._(ROWS.variables.name)}>
        <SettingBlock setting={ROWS.variables} className="flex flex-col gap-3">
          <p className="text-muted-foreground text-xs">
            {ROWS.variables.hint && i18n._(ROWS.variables.hint)}
          </p>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
            {HOOK_VARIABLES.map(({ name, meaning }) => (
              <Fragment key={name}>
                <dt className="font-mono">{name}</dt>
                <dd className="text-muted-foreground">{i18n._(meaning)}</dd>
              </Fragment>
            ))}
          </dl>
        </SettingBlock>
      </SettingsSection>
    </>
  );
}
