import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@createrington/ui";
import { ArrowRight, ChevronDown } from "lucide-react";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import { InstanceIcon } from "@/components/instance-icon";

export interface OwnValue {
  instance: Instance;
  value: string;
}

interface OwnValuesProps {
  name: string;
  owners: OwnValue[] | null;
  onOpen: (instance: string) => void;
}

function countOf(owners: number): string {
  return owners === 1
    ? "1 modpack uses its own value"
    : `${owners} modpacks use their own value`;
}

export function OwnValues({ name, owners, onOpen }: OwnValuesProps) {
  const [open, setOpen] = useState(false);

  return (
    <div className="flex h-4.5 items-center">
      {owners && owners.length > 0 && (
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger asChild>
            <button
              type="button"
              className="text-muted-foreground hover:text-foreground flex items-center gap-1 rounded-sm text-xs [&_svg]:size-3.5"
            >
              {countOf(owners.length)}
              <ChevronDown />
            </button>
          </PopoverTrigger>
          <PopoverContent
            aria-label={`Modpacks with their own ${name.toLowerCase()}`}
            align="start"
            sideOffset={6}
            collisionPadding={8}
            className="bg-card flex max-h-72 w-82 flex-col gap-0.5 overflow-y-auto rounded-lg p-1 text-sm"
          >
            {owners.map(({ instance, value }) => (
              <button
                key={instance.id}
                type="button"
                className="flex h-9 items-center gap-2.5 rounded-md px-2 text-left hover:bg-hover focus-ring-inset [&>svg]:size-3.5"
                onClick={() => {
                  setOpen(false);
                  onOpen(instance.id);
                }}
              >
                <InstanceIcon
                  modpack={modpackOf(instance)}
                  className="size-6 rounded-md"
                />
                <span className="min-w-0 flex-1 truncate">{instance.name}</span>
                <span className="text-muted-foreground tabular-nums">
                  {value}
                </span>
                <ArrowRight className="text-muted-foreground" />
              </button>
            ))}
          </PopoverContent>
        </Popover>
      )}
    </div>
  );
}
