import type { SkinVariant } from "@/lib/skins";
import { Choice, type ChoiceOption } from "@/pages/skins/components/Choice";

const ARMS: ChoiceOption<SkinVariant>[] = [
  { value: "classic", label: "Classic arms" },
  { value: "slim", label: "Slim arms" },
];

interface ArmsToggleProps {
  variant: SkinVariant;
  onChange: (variant: SkinVariant) => void;
}

export function ArmsToggle({ variant, onChange }: ArmsToggleProps) {
  return (
    <Choice
      label="Arms"
      options={ARMS}
      value={variant}
      className="grid-cols-2"
      onChange={onChange}
    />
  );
}
