import { Input } from "@createrington/ui";
import type {
  OptionsForm,
  OverrideRow as OverrideRowId,
} from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { problemOf } from "@/lib/draft";
import { useRevealFocus } from "@/hooks/use-reveal-focus";

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  launcherValue: string;
  row: Exclude<OverrideRowId, "memory" | "java" | "window" | "fullscreen">;
  text: "extraFlags" | "environment" | "preLaunch" | "wrapper" | "postExit";
  own:
    | "flagsOwn"
    | "environmentOwn"
    | "preLaunchOwn"
    | "wrapperOwn"
    | "postExitOwn";
  form: OptionsForm;
  disabled: boolean;
}

export function TypedRow({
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
  const problem = problemOf(draft.refusal, text);
  const custom = draft.values?.[own] === true;
  const [input, reveal] = useRevealFocus(custom);

  return (
    <OverrideRow
      name={name}
      hint={problem ?? hint}
      problem={problem !== null}
      own={custom}
      disabled={disabled}
      onChoose={(next) => {
        reveal(next);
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
