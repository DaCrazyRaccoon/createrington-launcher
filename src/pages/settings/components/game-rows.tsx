import { RotateCcw } from "lucide-react";
import { i18n } from "@lingui/core";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { BackupRows } from "@/pages/settings/components/backup-rows";
import { OverriddenRow } from "@/pages/settings/components/overridden-row";
import { TypedRow } from "@/pages/settings/components/typed-row";
import { WindowRows } from "@/pages/settings/components/window-rows";
import { problemOf } from "@/lib/draft";
import { isJvmDefault, NO_JVM_EXTRAS } from "@/lib/game-form";
import {
  ENVIRONMENT_EXAMPLE,
  FLAGS_EXAMPLE,
  javaName,
  LAUNCHER_JAVA,
  type PickedJava,
} from "@/lib/jvm";
import { gigabytes } from "@/lib/memory";
import { ownersOf, typedText } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { knownJavas, optionsWith } from "@/lib/java-options";
import { JavaSelect } from "@/components/java-select";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;

function pickedName({ path, java }: PickedJava): string {
  return java ? javaName(java) : path;
}

export function GameRows() {
  const { form, overrides, playing } = useSettings();
  const { stored, draft } = form;
  const values = draft.values;
  if (!stored || !values) return null;
  const chooseMemory = (memoryMb: number) => draft.change({ memoryMb });
  const javaOptions = optionsWith(
    knownJavas(
      stored.jvm.java,
      overrides?.java.map(({ instance, value }) => ({
        ...value,
        instance: instance.name,
      })) ?? [],
    ),
    values.java,
  );
  const refusal = problemOf(draft.refusal, "java");
  const javaProblem =
    refusal ??
    javaOptions.find((java) => java.path === values.java)?.problem ??
    null;

  return (
    <>
      <SettingsSection>
        <OverriddenRow
          setting={ROWS.memory}
          owners={ownersOf(overrides?.memory, gigabytes)}
          control={
            <MemorySlider
              label={i18n._(ROWS.memory.name)}
              memoryMb={values.memoryMb}
              range={stored.memory}
              disabled={playing}
              onMove={chooseMemory}
              onChoose={chooseMemory}
            />
          }
        />
      </SettingsSection>
      <SettingsSection title="Java">
        <OverriddenRow
          setting={ROWS.java}
          hint={javaProblem ?? undefined}
          problem={javaProblem !== null}
          owners={ownersOf(overrides?.java, pickedName)}
          control={
            <JavaSelect
              label={i18n._(ROWS.java.name)}
              options={javaOptions}
              chosen={values.java}
              launcherLabel={i18n._(LAUNCHER_JAVA)}
              disabled={playing}
              className="max-w-60"
              align="end"
              onChoose={(path) => draft.change({ java: path })}
            />
          }
        />
        <TypedRow
          setting={ROWS.flags}
          example={FLAGS_EXAMPLE}
          field="extraFlags"
          owners={ownersOf(overrides?.flags, typedText)}
        />
        <TypedRow
          setting={ROWS.environment}
          example={ENVIRONMENT_EXAMPLE}
          field="environment"
          owners={ownersOf(overrides?.environment, typedText)}
        />
        <SettingRow setting={ROWS.reset}>
          <SettingAction
            label={i18n._(ROWS.reset.name)}
            tone="destructive"
            disabled={playing || isJvmDefault(values.java !== null, values)}
            onClick={() => draft.change({ java: null, ...NO_JVM_EXTRAS })}
          >
            <RotateCcw />
          </SettingAction>
        </SettingRow>
      </SettingsSection>
      <WindowRows />
      <BackupRows />
    </>
  );
}
