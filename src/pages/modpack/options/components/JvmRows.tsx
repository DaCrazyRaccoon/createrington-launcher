import { useEffect, useRef } from "react";
import {
  Button,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import {
  isJvmDefault,
  type OptionsForm,
} from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { chooseJavaFile, javaName, type JvmSettings } from "@/lib/jvm";
import { showFailure } from "@/lib/toasts";
import { SettingRow } from "@/components/ui/setting-rows";

const LAUNCHER = "launcher";
const PICK = "pick";
const JAVA_HINT = "The Java that starts the game";
const LAUNCHER_JAVA = "Launcher's Java";
const NOT_INSTALLED = "Installed with the modpack";
const CHOOSE_JAVA = "Choose a Java";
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

interface JavaOption {
  path: string;
  label: string;
  problem: string | null;
}

function launcherJava(settings: JvmSettings): string {
  if (settings.java.kind !== "launcher") return LAUNCHER_JAVA;
  return settings.java.java ? javaName(settings.java.java) : NOT_INSTALLED;
}

function knownJavas(settings: JvmSettings): JavaOption[] {
  const known: JavaOption[] = [];
  const stored = settings.java.kind === "own" ? settings.java : null;
  if (stored) {
    known.push({
      path: stored.path,
      label: stored.java ? javaName(stored.java) : stored.path,
      problem: stored.problem,
    });
  }
  for (const other of settings.otherJavas) {
    if (known.some((java) => java.path === other.path)) continue;
    const name = other.java ? javaName(other.java) : other.path;
    known.push({
      path: other.path,
      label: `${name} · ${other.instance}`,
      problem: null,
    });
  }
  return known;
}

function JavaRow({ settings, form, disabled }: JvmRowsProps) {
  const { draft } = form;
  const own = draft.values?.javaOwn === true;
  const chosen = draft.values?.java ?? null;
  const known = knownJavas(settings);
  const picked =
    chosen === null || known.some((java) => java.path === chosen)
      ? null
      : { path: chosen, label: chosen, problem: null };
  const options = picked ? [...known, picked] : known;
  const current = own
    ? (options.find((java) => java.path === chosen) ?? null)
    : null;
  const refusal =
    draft.refusal?.field === "java" ? draft.refusal.message : null;
  const problem = refusal ?? current?.problem ?? null;

  function pick() {
    chooseJavaFile()
      .then((path) => {
        if (path) draft.change({ java: path });
      })
      .catch(showFailure);
  }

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
        <Select
          value={chosen ?? ""}
          disabled={disabled}
          onValueChange={(value) => {
            if (value === PICK) pick();
            else draft.change({ java: value });
          }}
        >
          <SelectTrigger
            size="sm"
            aria-label="Java runtime"
            className="w-75 max-w-full"
          >
            <SelectValue placeholder={CHOOSE_JAVA} />
          </SelectTrigger>
          <SelectContent align="start">
            {options.map((java) => (
              <SelectItem key={java.path} value={java.path}>
                {java.label}
              </SelectItem>
            ))}
            {options.length > 0 && <SelectSeparator />}
            <SelectItem value={PICK}>Choose a file</SelectItem>
          </SelectContent>
        </Select>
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
        value={custom ? (draft.values?.[text] ?? "") : ""}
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
        row="environment"
        text="environment"
        own="environmentOwn"
        form={form}
        disabled={disabled}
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
