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
import {
  isJvmDefault,
  JVM_DEFAULTS,
  type OptionsValues,
} from "@/pages/modpack/options/hooks/use-options-form";
import type { Draft } from "@/hooks/use-draft";
import { chooseJavaFile, javaName, type JvmSettings } from "@/lib/jvm";
import { showFailure } from "@/lib/toasts";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingText } from "@/components/ui/setting-rows";

const LAUNCHER = "launcher";
const PICK = "pick";
const LAUNCHER_HINT = "installed by the launcher for this version of Minecraft";
const LAUNCHER_PENDING_HINT =
  "Installed by the launcher for this version of Minecraft";
const NOT_INSTALLED_HINT = "Installed with the modpack";
const UNCHECKED_HINT = "Checked when you save";
const FLAGS_HINT = "Added after the launcher's own flags";
const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
const ENVIRONMENT_HINT = "NAME=value pairs the game starts with";
const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

interface JvmRowsProps {
  settings: JvmSettings;
  draft: Draft<OptionsValues>;
  disabled: boolean;
}

interface JavaOption {
  path: string;
  label: string;
  line: string;
  problem: string | null;
}

function launcherLine(settings: JvmSettings): string {
  if (settings.java.kind !== "launcher") return LAUNCHER_PENDING_HINT;
  return settings.java.java
    ? `${javaName(settings.java.java)}, ${LAUNCHER_HINT}`
    : NOT_INSTALLED_HINT;
}

function knownJavas(settings: JvmSettings): JavaOption[] {
  const known: JavaOption[] = [];
  const stored = settings.java.kind === "own" ? settings.java : null;
  if (stored) {
    const name = stored.java ? javaName(stored.java) : stored.path;
    known.push({
      path: stored.path,
      label: name,
      line: stored.problem ?? name,
      problem: stored.problem,
    });
  }
  for (const other of settings.otherJavas) {
    if (known.some((java) => java.path === other.path)) continue;
    const name = other.java ? javaName(other.java) : other.path;
    known.push({
      path: other.path,
      label: `${name} · ${other.instance}`,
      line: name,
      problem: null,
    });
  }
  return known;
}

function JavaRow({ settings, draft, disabled }: JvmRowsProps) {
  const chosen = draft.values?.java ?? null;
  const known = knownJavas(settings);
  const picked =
    chosen === null || known.some((java) => java.path === chosen)
      ? null
      : { path: chosen, label: chosen, line: UNCHECKED_HINT, problem: null };
  const options = picked ? [...known, picked] : known;
  const current = options.find((java) => java.path === chosen) ?? null;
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
    <div className="flex min-h-9 items-center justify-between gap-4">
      <div className="min-w-0">
        <p className="font-medium">Java runtime</p>
        <p
          className={cn(
            "text-xs",
            problem ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {problem ?? current?.line ?? launcherLine(settings)}
        </p>
        {chosen && (
          <Hint text={chosen} side="bottom">
            <p className="text-muted-foreground max-w-[46ch] truncate font-mono text-xs">
              {chosen}
            </p>
          </Hint>
        )}
      </div>
      <Select
        value={chosen ?? LAUNCHER}
        disabled={disabled}
        onValueChange={(value) => {
          if (value === PICK) pick();
          else draft.change({ java: value === LAUNCHER ? null : value });
        }}
      >
        <SelectTrigger size="sm" aria-label="Java runtime" className="max-w-60">
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="end">
          <SelectItem value={LAUNCHER}>Launcher's Java</SelectItem>
          {options.map((java) => (
            <SelectItem key={java.path} value={java.path}>
              {java.label}
            </SelectItem>
          ))}
          <SelectSeparator />
          <SelectItem value={PICK}>Choose a file</SelectItem>
        </SelectContent>
      </Select>
    </div>
  );
}

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  text: "extraFlags" | "environment";
  on: "extraFlagsOn" | "environmentOn";
  draft: Draft<OptionsValues>;
  disabled: boolean;
}

function TypedRow({
  name,
  hint,
  example,
  text,
  on,
  draft,
  disabled,
}: TypedRowProps) {
  const problem = draft.refusal?.field === text ? draft.refusal.message : null;
  const turnedOn = draft.values?.[on] ?? true;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <SettingText
          name={name}
          hint={problem ?? hint}
          problem={problem !== null}
        />
        <Switch
          checked={turnedOn}
          disabled={disabled}
          aria-label={`${name} on`}
          onCheckedChange={(checked) => draft.change({ [on]: checked })}
        />
      </div>
      <Input
        aria-label={name}
        aria-invalid={problem !== null || undefined}
        className={cn(
          "h-8 font-mono text-xs md:text-xs",
          !turnedOn && "opacity-50",
        )}
        placeholder={example}
        spellCheck={false}
        value={draft.values?.[text] ?? ""}
        disabled={disabled}
        onChange={(event) => draft.change({ [text]: event.target.value })}
      />
    </div>
  );
}

export function JvmRows({ settings, draft, disabled }: JvmRowsProps) {
  return (
    <>
      <JavaRow settings={settings} draft={draft} disabled={disabled} />
      <TypedRow
        name="Java arguments"
        hint={FLAGS_HINT}
        example={FLAGS_EXAMPLE}
        text="extraFlags"
        on="extraFlagsOn"
        draft={draft}
        disabled={disabled}
      />
      <TypedRow
        name="Environment variables"
        hint={ENVIRONMENT_HINT}
        example={ENVIRONMENT_EXAMPLE}
        text="environment"
        on="environmentOn"
        draft={draft}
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
          disabled={disabled || !draft.values || isJvmDefault(draft.values)}
          onClick={() => draft.change(JVM_DEFAULTS)}
        >
          <RotateCcw />
          Reset to defaults
        </Button>
      </SettingRow>
    </>
  );
}
