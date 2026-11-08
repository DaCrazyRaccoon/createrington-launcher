import { Tabs, TabsList } from "@createrington/ui";
import { SegmentTab } from "@/components/ui/tabs";

interface ChoicesProps<T extends string> {
  name: string;
  value: T;
  options: { value: T; label: string }[];
  onChoose: (value: T) => void;
}

export function Choices<T extends string>({
  name,
  value,
  options,
  onChoose,
}: ChoicesProps<T>) {
  return (
    <Tabs
      value={value}
      className="contents"
      onValueChange={(next) => onChoose(next as T)}
    >
      <TabsList aria-label={name} className="h-8 shrink-0 p-0.5">
        {options.map((option) => (
          <SegmentTab key={option.value} value={option.value}>
            {option.label}
          </SegmentTab>
        ))}
      </TabsList>
    </Tabs>
  );
}
