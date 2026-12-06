import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";

interface PickerProps<T extends string> {
  label: string;
  value: T;
  options: readonly { key: T; label: string }[];
  className?: string;
  onPick: (value: T) => void;
}

export function Picker<T extends string>({
  label,
  value,
  options,
  className,
  onPick,
}: PickerProps<T>) {
  return (
    <Select value={value} onValueChange={onPick as (value: string) => void}>
      <SelectTrigger size="sm" aria-label={label} className={className}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.key} value={option.key}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
