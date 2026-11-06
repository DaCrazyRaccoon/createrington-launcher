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
import { SETTINGS } from "@/lib/settingsSearch";
import { knownJavas, optionsWith } from "@/lib/javaOptions";
import { JavaSelect } from "@/components/java-select";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingBlock,
  SettingRow,
  SettingsSection,
  SettingText,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;
const LAUNCHER_JAVA = "Launcher's Java";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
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
        <SettingBlock
          setting={ROWS.memory}
          className="flex min-h-9 items-center justify-between gap-4"
        >
          <div>
            <SettingText setting={ROWS.memory} />
            <OwnValues
              name={ROWS.memory.name}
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
            label={ROWS.memory.name}
            memoryMb={values.memoryMb}
            range={stored.memory}
            disabled={playing}
            onMove={chooseMemory}
            onChoose={chooseMemory}
          />
        </SettingBlock>
      </SettingsSection>
      <SettingsSection title="Java">
        <SettingBlock
          setting={ROWS.java}
          className="flex min-h-9 items-center justify-between gap-4"
        >
          <div>
            <SettingText
              setting={ROWS.java}
              hint={javaProblem ?? undefined}
              problem={javaProblem !== null}
            />
            <OwnValues
              name={ROWS.java.name}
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
            label={ROWS.java.name}
            options={javaOptions}
            chosen={values.java}
            launcherLabel={LAUNCHER_JAVA}
            disabled={playing}
            className="max-w-60"
            align="end"
            onChoose={(path) => draft.change({ java: path })}
          />
        </SettingBlock>
        <TypedRow
          setting={ROWS.flags}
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
          setting={ROWS.environment}
          example={ENVIRONMENT_EXAMPLE}
          text="environment"
          on="environmentOn"
          values={values}
          owners={overrides ? textOwners(overrides.environment) : null}
          form={form}
          disabled={playing}
          onOpenOptions={onOpenOptions}
        />
        <SettingRow setting={ROWS.reset}>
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
