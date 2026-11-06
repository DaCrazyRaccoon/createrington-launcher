import { useEffect, useRef } from "react";
import { Button, Input, Switch } from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import {
  isJvmDefault,
  type SettingsForm,
  type SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import {
  OwnValues,
  type OwnValue,
} from "@/pages/settings/components/OwnValues";
import { javaName } from "@/lib/jvm";
import { gigabytes } from "@/lib/memory";
import type { Overrides } from "@/lib/settings";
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
const NONE = "None";

interface GameRowsProps {
  form: SettingsForm;
  overrides: Overrides | null;
  playing: boolean;
  onOpenOptions: (instance: string) => void;
}

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  text: "extraFlags" | "environment";
  on: "extraFlagsOn" | "environmentOn";
  values: SettingsValues;
  owners: OwnValue[] | null;
  form: SettingsForm;
  disabled: boolean;
  onOpenOptions: (instance: string) => void;
}

function TypedRow({
  name,
  hint,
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
  const problem = draft.refusal?.field === text ? draft.refusal.message : null;
  const shown = values[on];
  const input = useRef<HTMLInputElement>(null);
  const focusing = useRef(false);

  useEffect(() => {
    const field = input.current;
    if (!shown || !focusing.current || !field) return;
    focusing.current = false;
    const frame = requestAnimationFrame(() => {
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
    });
    return () => cancelAnimationFrame(frame);
  }, [shown]);

  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <div>
          <SettingText
            name={name}
            hint={problem ?? hint}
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
            focusing.current = next;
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
    </div>
  );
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
  const owners = (
    entries: { instance: OwnValue["instance"]; text: string }[],
  ) =>
    entries.map(({ instance, text }) => ({
      instance,
      value: text === "" ? NONE : text,
    }));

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
          owners={overrides ? owners(overrides.flags) : null}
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
          owners={overrides ? owners(overrides.environment) : null}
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
    </>
  );
}
