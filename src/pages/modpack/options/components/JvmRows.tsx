import { useEffect, useRef } from "react";
import {
  Button,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import {
  isJvmDefault,
  type OptionsForm,
} from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { javaName, type JvmSettings } from "@/lib/jvm";
import { knownJavas, optionsWith } from "@/lib/javaOptions";
import { JavaSelect } from "@/components/java-select";
import { SettingRow } from "@/components/ui/setting-rows";

const LAUNCHER = "launcher";
const JAVA_HINT = "The Java that starts the game";
const LAUNCHER_JAVA = "Launcher's Java";
const NOT_INSTALLED = "Installed with the modpack";
const FLAGS_HINT = "Added after the launcher's own flags";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
const ENVIRONMENT_HINT = "NAME=value pairs the game starts with";
const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

interface JvmRowsProps {
  settings: JvmSettings;
  form: OptionsForm;
  disabled: boolean;
}

function launcherJava(settings: JvmSettings): string {
  if (settings.java.kind !== "launcher") return LAUNCHER_JAVA;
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
  const refusal =
    draft.refusal?.field === "java" ? draft.refusal.message : null;
  const launcherProblem =
    !own && settings.java.kind === "launcher" ? settings.java.problem : null;
  const problem = refusal ?? current?.problem ?? launcherProblem;

  return (
    <OverrideRow
      name="Java runtime"
      hint={problem ?? JAVA_HINT}
      problem={problem !== null}
      own={own}
      disabled={disabled}
      onChoose={(next) => form.choose("java", next)}
    >
      {own ? (
        <JavaSelect
          label="Java runtime"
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
            aria-label="Java runtime"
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

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  launcherValue: string;
  row: "flags" | "environment";
  text: "extraFlags" | "environment";
  own: "flagsOwn" | "environmentOwn";
  form: OptionsForm;
  disabled: boolean;
}

function TypedRow({
  name,
  hint,
  example,
  launcherValue,
  row,
  text,
  own,
  form,
  disabled,
}: TypedRowProps) {
  const { draft } = form;
  const problem = draft.refusal?.field === text ? draft.refusal.message : null;
  const custom = draft.values?.[own] === true;
  const input = useRef<HTMLInputElement>(null);
  const focusing = useRef(false);

  useEffect(() => {
    const field = input.current;
    if (!custom || !focusing.current || !field) return;
    focusing.current = false;
    const frame = requestAnimationFrame(() => {
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
    });
    return () => cancelAnimationFrame(frame);
  }, [custom]);

  return (
    <OverrideRow
      name={name}
      hint={problem ?? hint}
      problem={problem !== null}
      own={custom}
      disabled={disabled}
      onChoose={(next) => {
        focusing.current = next;
        form.choose(row, next);
      }}
    >
      <Input
        ref={input}
        aria-label={name}
        aria-invalid={problem !== null || undefined}
        className="h-8 font-mono text-xs md:text-xs"
        placeholder={custom ? example : undefined}
        spellCheck={false}
        value={custom ? (draft.values?.[text] ?? "") : launcherValue}
        disabled={disabled || !custom}
        onChange={(event) => draft.change({ [text]: event.target.value })}
      />
    </OverrideRow>
  );
}

export function JvmRows({ settings, form, disabled }: JvmRowsProps) {
  const values = form.draft.values;

  return (
    <>
      <JavaRow settings={settings} form={form} disabled={disabled} />
      <TypedRow
        name="Java arguments"
        hint={FLAGS_HINT}
        example={FLAGS_EXAMPLE}
        launcherValue={settings.launcherFlags}
        row="flags"
        text="extraFlags"
        own="flagsOwn"
        form={form}
        disabled={disabled}
      />
      <TypedRow
        name="Environment variables"
        hint={ENVIRONMENT_HINT}
        example={ENVIRONMENT_EXAMPLE}
        launcherValue={settings.launcherEnvironment}
        row="environment"
        text="environment"
        own="environmentOwn"
        form={form}
        disabled={disabled}
      />
      <SettingRow
        name="Reset"
        hint="Back to the launcher's Java, arguments and variables"
      >
        <Button
          variant="outline"
          tone="destructive"
          size="sm"
          className="mb-1"
          disabled={disabled || !values || isJvmDefault(values)}
          onClick={form.reset}
        >
          <RotateCcw />
          Reset to defaults
        </Button>
      </SettingRow>
    </>
  );
}
