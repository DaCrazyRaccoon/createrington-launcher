import { Button } from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import {
  isJvmDefault,
  type SettingsForm,
} from "@/pages/settings/hooks/use-settings-form";
import { BackupRows } from "@/pages/settings/components/BackupRows";
import { OwnValues } from "@/pages/settings/components/OwnValues";
import { TypedRow } from "@/pages/settings/components/TypedRow";
import { WindowRows } from "@/pages/settings/components/WindowRows";
import { javaName } from "@/lib/jvm";
import { gigabytes } from "@/lib/memory";
import { textOwners, type Overrides } from "@/lib/settings";
import { knownJavas, optionsWith } from "@/lib/javaOptions";
import { JavaSelect } from "@/components/java-select";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingRow,
  SettingsSection,
  SettingText,
} from "@/components/ui/setting-rows";

const MEMORY_NAME = "Memory allocation";
const JAVA_NAME = "Java runtime";
const JAVA_HINT = "Starts every modpack without a Java of its own";
const LAUNCHER_JAVA = "Launcher's Java";
const FLAGS_NAME = "Java arguments";
const FLAGS_HINT = "Passed to every modpack without arguments of its own";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
const ENVIRONMENT_NAME = "Environment variables";
const ENVIRONMENT_HINT =
  "NAME=value pairs for every modpack without variables of its own";
const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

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
      overrides?.java.map(({ instance, path, java }) => ({
        path,
        instance: instance.name,
        java,
      })) ?? [],
    ),
    values.java,
  );
  const refusal =
    draft.refusal?.field === "java" ? draft.refusal.message : null;
  const javaProblem =
    refusal ??
    javaOptions.find((java) => java.path === values.java)?.problem ??
    null;

  return (
    <>
      <SettingsSection title="Memory">
        <div className="flex min-h-9 items-center justify-between gap-4">
          <div>
            <SettingText
              name={MEMORY_NAME}
              hint="How much memory Minecraft may use"
            />
            <OwnValues
              name={MEMORY_NAME}
              owners={
                overrides?.memory.map(({ instance, memoryMb }) => ({
                  instance,
                  value: gigabytes(memoryMb),
                })) ?? null
              }
              onOpen={onOpenOptions}
            />
          </div>
          <MemorySlider
            label={MEMORY_NAME}
            memoryMb={values.memoryMb}
            range={stored.memory}
            disabled={playing}
            onMove={chooseMemory}
            onChoose={chooseMemory}
          />
        </div>
      </SettingsSection>
      <SettingsSection title="Java">
        <div className="flex min-h-9 items-center justify-between gap-4">
          <div>
            <SettingText
              name={JAVA_NAME}
              hint={javaProblem ?? JAVA_HINT}
              problem={javaProblem !== null}
            />
            <OwnValues
              name={JAVA_NAME}
              owners={
                overrides?.java.map(({ instance, path, java }) => ({
                  instance,
                  value: java ? javaName(java) : path,
                })) ?? null
              }
              onOpen={onOpenOptions}
            />
          </div>
          <JavaSelect
            label={JAVA_NAME}
            options={javaOptions}
            chosen={values.java}
            launcherLabel={LAUNCHER_JAVA}
            disabled={playing}
            className="max-w-60"
            align="end"
            onChoose={(path) => draft.change({ java: path })}
          />
        </div>
        <TypedRow
          name={FLAGS_NAME}
          hint={FLAGS_HINT}
          example={FLAGS_EXAMPLE}
          text="extraFlags"
          on="extraFlagsOn"
          values={values}
          owners={overrides ? textOwners(overrides.flags) : null}
          form={form}
          disabled={playing}
          onOpenOptions={onOpenOptions}
        />
        <TypedRow
          name={ENVIRONMENT_NAME}
          hint={ENVIRONMENT_HINT}
          example={ENVIRONMENT_EXAMPLE}
          text="environment"
          on="environmentOn"
          values={values}
          owners={overrides ? textOwners(overrides.environment) : null}
          form={form}
          disabled={playing}
          onOpenOptions={onOpenOptions}
        />
        <SettingRow
          name="Reset"
          hint="Back to the launcher's Java, no arguments and no variables"
        >
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            className="mb-1"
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
            Reset to defaults
          </Button>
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
