import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/override-row";
import { problemOf } from "@/lib/draft";
import { switchOf, type TypedField } from "@/lib/game-form";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { TypedInput } from "@/components/typed-input";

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
      <TypedInput
        ref={input}
        name={name}
        example={example}
        value={custom ? (draft.values?.[field] ?? "") : launcherValue}
        on={custom}
        disabled={disabled}
        problem={problem !== null}
        onChange={(text) => draft.change({ [field]: text })}
      />
    </OverrideRow>
  );
}
