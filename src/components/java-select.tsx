import {
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { t } from "@lingui/core/macro";
import { Select } from "@/components/ui/select";
import type { JavaOption } from "@/lib/java-options";
import { chooseJavaFile } from "@/lib/jvm";
import { showFailure } from "@/components/toasts/show";

const LAUNCHER = "launcher";
const PICK = "pick";

interface JavaSelectProps {
  label: string;
  options: JavaOption[];
  chosen: string | null;
  launcherLabel?: string;
  disabled: boolean;
  className?: string;
  align: "start" | "end";
  onChoose: (path: string | null) => void;
}

export function JavaSelect({
  label,
  options,
  chosen,
  launcherLabel,
  disabled,
  className,
  align,
  onChoose,
}: JavaSelectProps) {
  function pick() {
    chooseJavaFile()
      .then((path) => {
        if (path) onChoose(path);
      })
      .catch(showFailure);
  }

  return (
    <Select
      value={chosen ?? (launcherLabel ? LAUNCHER : "")}
      disabled={disabled}
      onValueChange={(value) => {
        if (value === PICK) pick();
        else onChoose(value === LAUNCHER ? null : value);
      }}
    >
      <SelectTrigger size="sm" aria-label={label} className={className}>
        <SelectValue placeholder={t`Select Java`} />
      </SelectTrigger>
      <SelectContent align={align}>
        {launcherLabel && (
          <SelectItem value={LAUNCHER}>{launcherLabel}</SelectItem>
        )}
        {options.map((java) => (
          <SelectItem key={java.path} value={java.path}>
            {java.label}
          </SelectItem>
        ))}
        {(launcherLabel || options.length > 0) && <SelectSeparator />}
        <SelectItem value={PICK}>{t`Browse`}</SelectItem>
      </SelectContent>
    </Select>
  );
}
