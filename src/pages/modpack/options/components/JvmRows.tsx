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
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import type { Jvm } from "@/pages/modpack/options/hooks/use-jvm";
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
const NONE = "none";
const LAUNCHER_HINT = "Installed by the launcher for this version of Minecraft";
const NOT_INSTALLED_HINT = "Installed with the modpack";
const FLAGS_HINT = "Added after the launcher's own flags";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";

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

function PresetRow({ jvm, settings, disabled }: JvmRowsProps) {
  const shown =
    settings.presets.find((preset) => preset.id === settings.preset) ??
    settings.presets[0] ??
    null;

  return (
    <div className="flex flex-col gap-2">
      <SettingRow
        name="Flag preset"
        hint="A known set of flags for a modded client"
      >
        <Select
          value={settings.preset ?? NONE}
          disabled={disabled || settings.presets.length === 0}
          onValueChange={(value) =>
            jvm.choosePreset(
              value === NONE
                ? null
                : (value as JvmSettings["presets"][number]["id"]),
            )
          }
        >
          <SelectTrigger size="sm" aria-label="Flag preset">
            <SelectValue />
          </SelectTrigger>
          <SelectContent align="end">
            <SelectItem value={NONE}>None</SelectItem>
            {settings.presets.map((preset) => (
              <SelectItem key={preset.id} value={preset.id}>
                {preset.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </SettingRow>
      {shown && (
        <div className="bg-muted/40 rounded-md px-3 py-2">
          <p className="text-muted-foreground text-xs">
            {shown.name} {shown.id === settings.preset ? "adds" : "would add"}{" "}
            {shown.flags.length} flags for {COLLECTOR_NAMES[settings.collector]}
          </p>
          <p className="text-muted-foreground mt-1 font-mono text-[11.5px] leading-relaxed break-all select-text">
            {shown.flags.join(" ")}
          </p>
        </div>
      )}
    </div>
  );
}

function FlagsField({ jvm, disabled }: JvmRowsProps) {
  const problem = jvm.flagsProblem;

  return (
    <div className="flex flex-col gap-2">
      <SettingText
        name="Extra JVM flags"
        hint={problem ?? FLAGS_HINT}
        problem={problem !== null}
      />
      <Input
        aria-label="Extra JVM flags"
        aria-invalid={problem !== null || undefined}
        className="h-8 font-mono text-xs md:text-xs"
        placeholder={FLAGS_EXAMPLE}
        spellCheck={false}
        value={jvm.flags}
        disabled={disabled}
        onChange={(event) => jvm.typeFlags(event.target.value)}
        onBlur={jvm.saveFlags}
        onKeyDown={(event) => {
          if (event.key === "Enter") jvm.saveFlags();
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
      <PresetRow jvm={jvm} settings={settings} disabled={disabled} />
      <FlagsField jvm={jvm} settings={settings} disabled={disabled} />
      <SettingRow
        name="Reset"
        hint="Back to the launcher's Java, Java's default collector and no flags"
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
