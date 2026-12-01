import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@createrington/ui";
import { plural } from "@lingui/core/macro";
import { ArrowRight, ChevronDown } from "lucide-react";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import { InstanceIcon } from "@/components/instance-icon";
import { Row } from "@/components/ui/row";

export interface OwnValue {
  instance: Instance;
  value: string;
}

interface OwnValuesProps {
  label: string;
  owners: OwnValue[] | null;
  onOpen: (instance: string) => void;
}

function countOf(owners: number): string {
  return plural(owners, {
    one: "# instance uses its own value",
    other: "# instances use their own value",
  });
}

export function OwnValues({ label, owners, onOpen }: OwnValuesProps) {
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
            aria-label={label}
            align="start"
            sideOffset={6}
            collisionPadding={8}
            className="bg-card flex max-h-72 w-82 flex-col gap-0.5 overflow-y-auto rounded-lg p-1 text-sm"
          >
            {owners.map(({ instance, value }) => (
              <Row
                key={instance.id}
                className="h-9 gap-2.5 px-2 [&>svg]:size-3.5"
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
                <span className="text-muted-foreground max-w-[55%] truncate tabular-nums">
                  {value}
                </span>
                <ArrowRight className="text-muted-foreground" />
              </Row>
            ))}
          </PopoverContent>
        </Popover>
      )}
    </div>
  );
}
