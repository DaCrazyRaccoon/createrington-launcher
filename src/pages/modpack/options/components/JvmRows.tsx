import { i18n } from "@lingui/core";
import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { TypedRow } from "@/pages/modpack/options/components/TypedRow";
import { problemOf } from "@/lib/draft";
import { isJvmDefault } from "@/lib/gameForm";
import {
  ENVIRONMENT_EXAMPLE,
  FLAGS_EXAMPLE,
  javaName,
  LAUNCHER_JAVA,
  type JvmSettings,
} from "@/lib/jvm";
import { GAME_SETTINGS } from "@/lib/gameSettings";
import { knownJavas, optionsWith } from "@/lib/javaOptions";
import { Select } from "@/components/ui/select";
import { JavaSelect } from "@/components/java-select";
import { SettingAction, SettingRow } from "@/components/ui/setting-rows";

const ROWS = GAME_SETTINGS;
const LAUNCHER = "launcher";
const JAVA_HINT = "Java used to run the game";
const NOT_INSTALLED = "Installed with the modpack";
const FLAGS_HINT = "Added after the launcher's own arguments";
const ENVIRONMENT_HINT = "NAME=value pairs set for the game";

interface JvmRowsProps {
  settings: JvmSettings;
  form: OptionsForm;
  disabled: boolean;
}

function launcherJava(settings: JvmSettings): string {
  if (settings.java.kind !== "launcher") return i18n._(LAUNCHER_JAVA);
  return settings.java.java ? javaName(settings.java.java) : NOT_INSTALLED;
}

function JavaRow({ settings, form, disabled }: JvmRowsProps) {
  const { draft } = form;
  const own = draft.values?.javaOwn === true;
  const chosen = draft.values?.java ?? null;
  const options = optionsWith(
    knownJavas(settings.java, settings.otherJavas),
    chosen,
  );
  const current = own
    ? (options.find((java) => java.path === chosen) ?? null)
    : null;
  const refusal = problemOf(draft.refusal, "java");
  const launcherProblem =
    !own && settings.java.kind === "launcher" ? settings.java.problem : null;
  const problem = refusal ?? current?.problem ?? launcherProblem;

  return (
    <OverrideRow
      name={i18n._(ROWS.java.name)}
      hint={problem ?? JAVA_HINT}
      problem={problem !== null}
      own={own}
      disabled={disabled}
      onChoose={(next) => form.choose("java", next)}
    >
      {own ? (
        <JavaSelect
          label={i18n._(ROWS.java.name)}
          options={options}
          chosen={chosen}
          disabled={disabled}
          className="w-75 max-w-full"
          align="start"
          onChoose={(path) => draft.change({ java: path })}
        />
      ) : (
        <Select value={LAUNCHER} disabled>
          <SelectTrigger
            size="sm"
            aria-label={i18n._(ROWS.java.name)}
            className="w-75 max-w-full"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={LAUNCHER}>{launcherJava(settings)}</SelectItem>
          </SelectContent>
        </Select>
      )}
    </OverrideRow>
  );
}

export function JvmRows({ settings, form, disabled }: JvmRowsProps) {
  const values = form.draft.values;

  return (
    <>
      <JavaRow settings={settings} form={form} disabled={disabled} />
      <TypedRow
        name={i18n._(ROWS.flags.name)}
        hint={FLAGS_HINT}
        example={FLAGS_EXAMPLE}
        launcherValue={settings.launcherFlags}
        field="extraFlags"
        form={form}
        disabled={disabled}
      />
      <TypedRow
        name={i18n._(ROWS.environment.name)}
        hint={ENVIRONMENT_HINT}
        example={ENVIRONMENT_EXAMPLE}
        launcherValue={settings.launcherEnvironment}
        field="environment"
        form={form}
        disabled={disabled}
      />
      <SettingRow
        name={i18n._(ROWS.reset.name)}
        hint="Restores the launcher's Java, arguments and variables"
      >
        <SettingAction
          label={i18n._(ROWS.reset.name)}
          tone="destructive"
          disabled={disabled || !values || isJvmDefault(values.javaOwn, values)}
          onClick={form.reset}
        >
          <RotateCcw />
        </SettingAction>
      </SettingRow>
    </>
  );
}
