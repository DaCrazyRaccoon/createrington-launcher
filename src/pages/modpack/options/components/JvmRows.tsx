import {
  Button,
  cn,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import type { Jvm, TypedField } from "@/pages/modpack/options/hooks/use-jvm";
import {
  COLLECTOR_NAMES,
  isJvmDefault,
  javaName,
  type JavaSetting,
  type JvmSettings,
  type OtherJava,
} from "@/lib/jvm";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingText } from "@/components/ui/setting-rows";

const LAUNCHER = "launcher";
const PICK = "pick";
const LAUNCHER_HINT = "Installed by the launcher for this version of Minecraft";
const NOT_INSTALLED_HINT = "Installed with the modpack";
const OFF_HINT = "Kept, but the game starts without them";
const FLAGS_HINT = "Added after the launcher's own flags";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
const ENVIRONMENT_HINT = "NAME=value pairs the game starts with";
const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

interface JvmRowsProps {
  jvm: Jvm;
  settings: JvmSettings;
  disabled: boolean;
}

function javaLine(java: JavaSetting, problem: string | null): string {
  if (problem) return problem;
  if (java.kind === "launcher") {
    return java.java
      ? `${javaName(java.java)}, ${LAUNCHER_HINT.toLowerCase()}`
      : NOT_INSTALLED_HINT;
  }
  if (java.problem) return java.problem;
  return java.java ? javaName(java.java) : java.path;
}

function otherLabel(other: OtherJava): string {
  const name = other.java ? javaName(other.java) : other.path;
  return `${name} · ${other.instance}`;
}

function JavaRow({ jvm, settings, disabled }: JvmRowsProps) {
  const java = settings.java;
  const own = java.kind === "own" ? java : null;
  const problem = jvm.javaProblem ?? own?.problem ?? null;
  const ownListed =
    own !== null &&
    settings.otherJavas.some((other) => other.path === own.path);

  return (
    <div className="flex min-h-9 items-center justify-between gap-4">
      <div className="min-w-0">
        <p className="font-medium">Java runtime</p>
        <p
          className={cn(
            "text-xs",
            problem ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {javaLine(java, jvm.javaProblem)}
        </p>
        {own && (
          <Hint text={own.path} side="bottom">
            <p className="text-muted-foreground max-w-[46ch] truncate font-mono text-xs">
              {own.path}
            </p>
          </Hint>
        )}
      </div>
      <Select
        value={own?.path ?? LAUNCHER}
        disabled={disabled}
        onValueChange={(value) => {
          if (value === PICK) jvm.pickJava();
          else jvm.chooseJava(value === LAUNCHER ? null : value);
        }}
      >
        <SelectTrigger size="sm" aria-label="Java runtime" className="max-w-60">
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="end">
          <SelectItem value={LAUNCHER}>Launcher's Java</SelectItem>
          {own && !ownListed && (
            <SelectItem value={own.path}>
              {own.java ? javaName(own.java) : own.path}
            </SelectItem>
          )}
          {settings.otherJavas.map((other) => (
            <SelectItem key={other.path} value={other.path}>
              {otherLabel(other)}
            </SelectItem>
          ))}
          <SelectSeparator />
          <SelectItem value={PICK}>Choose a file</SelectItem>
        </SelectContent>
      </Select>
    </div>
  );
}

function CollectorRow({ jvm, settings, disabled }: JvmRowsProps) {
  return (
    <SettingRow
      name="Garbage collector"
      hint="How Java frees memory the game no longer uses"
    >
      <Select
        value={settings.collector}
        disabled={disabled}
        onValueChange={(value) =>
          jvm.chooseCollector(value as JvmSettings["collector"])
        }
      >
        <SelectTrigger size="sm" aria-label="Garbage collector">
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="end">
          {settings.collectors.map((collector) => (
            <SelectItem key={collector} value={collector}>
              {COLLECTOR_NAMES[collector]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </SettingRow>
  );
}

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  field: TypedField;
  on: boolean;
  disabled: boolean;
}

function TypedRow({ name, hint, example, field, on, disabled }: TypedRowProps) {
  const problem = field.problem;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <SettingText
          name={name}
          hint={problem ?? (on ? hint : OFF_HINT)}
          problem={problem !== null}
        />
        <Switch
          checked={on}
          disabled={disabled}
          aria-label={`${name} on`}
          onCheckedChange={field.turn}
        />
      </div>
      <Input
        aria-label={name}
        aria-invalid={problem !== null || undefined}
        className={cn("h-8 font-mono text-xs md:text-xs", !on && "opacity-50")}
        placeholder={example}
        spellCheck={false}
        value={field.text}
        disabled={disabled}
        onChange={(event) => field.type(event.target.value)}
        onBlur={field.save}
        onKeyDown={(event) => {
          if (event.key === "Enter") field.save();
        }}
      />
    </div>
  );
}

export function JvmRows({ jvm, settings, disabled }: JvmRowsProps) {
  return (
    <>
      <JavaRow jvm={jvm} settings={settings} disabled={disabled} />
      <CollectorRow jvm={jvm} settings={settings} disabled={disabled} />
      <TypedRow
        name="Java arguments"
        hint={FLAGS_HINT}
        example={FLAGS_EXAMPLE}
        field={jvm.flags}
        on={settings.extraFlagsOn}
        disabled={disabled}
      />
      <TypedRow
        name="Environment variables"
        hint={ENVIRONMENT_HINT}
        example={ENVIRONMENT_EXAMPLE}
        field={jvm.environment}
        on={settings.environmentOn}
        disabled={disabled}
      />
      <SettingRow
        name="Reset"
        hint="Back to the launcher's Java, Java's default collector, no arguments and no variables"
      >
        <Button
          variant="outline"
          size="sm"
          className="mb-1"
          disabled={disabled || isJvmDefault(settings)}
          onClick={jvm.reset}
        >
          <RotateCcw />
          Reset to defaults
        </Button>
      </SettingRow>
    </>
  );
}
