import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { SkinVariant } from "@/lib/skins";
import { Choice } from "@/pages/skins/components/choice";

const ARMS: { value: SkinVariant; label: MessageDescriptor }[] = [
  {
    value: "classic",
    label: msg({
      message: "Classic",
      comment: "Arms of a skin, four pixels wide",
    }),
  },
  {
    value: "slim",
    label: msg({
      message: "Slim",
      comment: "Arms of a skin, three pixels wide",
    }),
  },
];

interface ArmsToggleProps {
  variant: SkinVariant;
  onChange: (variant: SkinVariant) => void;
}

export function ArmsToggle({ variant, onChange }: ArmsToggleProps) {
  return (
    <Choice
      label={t`Arms`}
      options={ARMS.map(({ value, label }) => ({
        value,
        label: i18n._(label),
      }))}
      value={variant}
      className="grid-cols-2"
      onChange={onChange}
    />
  );
}
