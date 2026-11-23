import { Input } from "@createrington/ui";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { problemOf } from "@/lib/draft";
import { switchOf, type TypedField } from "@/lib/gameForm";
import { useRevealFocus } from "@/hooks/use-reveal-focus";

interface TypedRowProps {
  name: string;
  hint: string;
  example: string;
  launcherValue: string;
  field: TypedField;
  form: OptionsForm;
  disabled: boolean;
}

export function TypedRow({
  name,
  hint,
  example,
  launcherValue,
  field,
  form,
  disabled,
}: TypedRowProps) {
  const { draft } = form;
  const problem = problemOf(draft.refusal, field);
  const custom = draft.values?.[switchOf(field)] === true;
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
        form.choose(field, next);
      }}
    >
      <Input
        ref={input}
        aria-label={name}
        aria-invalid={problem !== null || undefined}
        className="h-8 font-mono text-xs md:text-xs"
        placeholder={custom ? example : undefined}
        spellCheck={false}
        value={custom ? (draft.values?.[field] ?? "") : launcherValue}
        disabled={disabled || !custom}
        onChange={(event) => draft.change({ [field]: event.target.value })}
      />
    </OverrideRow>
  );
}
