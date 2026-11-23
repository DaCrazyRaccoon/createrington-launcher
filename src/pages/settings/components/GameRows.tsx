import { RotateCcw } from "lucide-react";
import {
  isJvmDefault,
  type SettingsForm,
} from "@/pages/settings/hooks/use-settings-form";
import { BackupRows } from "@/pages/settings/components/BackupRows";
import { OverriddenRow } from "@/pages/settings/components/OverriddenRow";
import { TypedRow } from "@/pages/settings/components/TypedRow";
import { WindowRows } from "@/pages/settings/components/WindowRows";
import { problemOf } from "@/lib/draft";
import { javaName, type PickedJava } from "@/lib/jvm";
import { gigabytes } from "@/lib/memory";
import { ownersOf, typedText, type Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { knownJavas, optionsWith } from "@/lib/javaOptions";
import { JavaSelect } from "@/components/java-select";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;
const LAUNCHER_JAVA = "Launcher's Java";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

function pickedName({ path, java }: PickedJava): string {
  return java ? javaName(java) : path;
}

interface GameRowsProps {
  form: SettingsForm;
  overrides: Overrides | null;
  playing: boolean;
  onOpenOptions: (instance: string) => void;
}

export function GameRows({
  form,
  overrides,
  playing,
  onOpenOptions,
}: GameRowsProps) {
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
          onOpenOptions={onOpenOptions}
          control={
            <MemorySlider
              label={ROWS.memory.name}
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
          onOpenOptions={onOpenOptions}
          control={
            <JavaSelect
              label={ROWS.java.name}
              options={javaOptions}
              chosen={values.java}
              launcherLabel={LAUNCHER_JAVA}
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
          text="extraFlags"
          on="extraFlagsOn"
          values={values}
          owners={ownersOf(overrides?.flags, typedText)}
          form={form}
          disabled={playing}
          onOpenOptions={onOpenOptions}
        />
        <TypedRow
          setting={ROWS.environment}
          example={ENVIRONMENT_EXAMPLE}
          text="environment"
          on="environmentOn"
          values={values}
          owners={ownersOf(overrides?.environment, typedText)}
          form={form}
          disabled={playing}
          onOpenOptions={onOpenOptions}
        />
        <SettingRow setting={ROWS.reset}>
          <SettingAction
            tone="destructive"
            disabled={playing || isJvmDefault(values)}
            onClick={() =>
              draft.change({
                java: null,
                extraFlags: "",
                extraFlagsOn: false,
                environment: "",
                environmentOn: false,
              })
            }
          >
            <RotateCcw />
            Reset
          </SettingAction>
        </SettingRow>
      </SettingsSection>
      <WindowRows
        form={form}
        overrides={overrides}
        playing={playing}
        onOpenOptions={onOpenOptions}
      />
      <BackupRows
        form={form}
        overrides={overrides}
        onOpenOptions={onOpenOptions}
      />
    </>
  );
}
