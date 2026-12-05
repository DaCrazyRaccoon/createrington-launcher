import type { KeyboardEvent } from "react";
import { cn } from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import { Check } from "lucide-react";
import type { Look, Theme } from "@/lib/theme";

const THEMES: { value: Theme; label: MessageDescriptor; looks: Look[] }[] = [
  {
    value: "dark",
    label: msg({ message: "Dark", comment: "Theme" }),
    looks: ["dark"],
  },
  {
    value: "oled",
    label: msg({ message: "OLED", comment: "Theme: black for OLED screens" }),
    looks: ["oled"],
  },
  {
    value: "light",
    label: msg({ message: "Light", comment: "Theme" }),
    looks: ["light"],
  },
  {
    value: "system",
    label: msg({
      message: "System",
      context: "Theme",
      comment: "Theme that follows the system setting",
    }),
    looks: ["dark", "light"],
  },
];

const NEXT_KEYS = ["ArrowRight", "ArrowDown"];
const PREVIOUS_KEYS = ["ArrowLeft", "ArrowUp"];

const SPLIT = "[clip-path:polygon(58%_0,100%_0,100%_100%,42%_100%)]";

const LOOK_CLASSES: Record<Look, string> = {
  dark: "dark",
  oled: "dark oled",
  light: "light",
};

function Miniature({ look, split }: { look: Look; split?: boolean }) {
  return (
    <div
      className={cn(
        LOOK_CLASSES[look],
        "bg-background ring-edge absolute inset-0 flex rounded-md ring-1 ring-inset",
        split && SPLIT,
      )}
    >
      <div className="bg-sidebar border-edge flex w-[28%] flex-col gap-1 border-r px-[5px] py-[7px]">
        <i className="bg-primary h-1 w-3/4 rounded-full" />
        <i className="bg-foreground/28 h-1 w-3/5 rounded-full" />
        <i className="bg-foreground/28 h-1 w-[85%] rounded-full" />
      </div>
      <div className="flex flex-1 flex-col gap-[5px] px-2 py-[7px]">
        <i className="bg-foreground/80 h-[5px] w-[38%] rounded-xs" />
        <i className="bg-card ring-edge h-3.5 rounded-[3px] ring-1 ring-inset" />
        <i className="bg-card ring-edge h-3.5 rounded-[3px] ring-1 ring-inset" />
        <i className="bg-primary mt-auto h-[7px] w-[34%] rounded-xs" />
      </div>
    </div>
  );
}

interface ThemeCardsProps {
  name: string;
  value: Theme;
  onChoose: (value: Theme) => void;
}

export function ThemeCards({ name, value, onChoose }: ThemeCardsProps) {
  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const step = NEXT_KEYS.includes(event.key)
      ? 1
      : PREVIOUS_KEYS.includes(event.key)
        ? -1
        : 0;
    if (!step) return;
    event.preventDefault();
    const at = THEMES.findIndex((theme) => theme.value === value);
    const next = THEMES[(at + step + THEMES.length) % THEMES.length];
    onChoose(next.value);
    event.currentTarget
      .querySelector<HTMLButtonElement>(`[data-theme="${next.value}"]`)
      ?.focus();
  }

  return (
    <div
      role="radiogroup"
      aria-label={name}
      className="grid grid-cols-4 gap-3"
      onKeyDown={onKeyDown}
    >
      {THEMES.map(({ value: theme, label, looks }) => {
        const chosen = theme === value;
        return (
          <button
            key={theme}
            type="button"
            role="radio"
            aria-checked={chosen}
            tabIndex={chosen ? 0 : -1}
            data-theme={theme}
            className={cn(
              "focus-ring hover:bg-hover flex flex-col gap-0.5 rounded-lg border p-1.5 pb-0 text-left transition-colors",
              chosen
                ? "border-primary ring-primary ring-1 ring-inset"
                : "border-border",
            )}
            onClick={() => onChoose(theme)}
          >
            <div className="relative aspect-[16/10] w-full overflow-hidden rounded-md">
              {looks.map((look, index) => (
                <Miniature key={look} look={look} split={index > 0} />
              ))}
            </div>
            <span
              className={cn(
                "flex h-7.5 items-center justify-between pr-1 pl-1.5 text-[13px] font-medium",
                chosen ? "text-foreground" : "text-muted-foreground",
              )}
            >
              {i18n._(label)}
              <span
                aria-hidden
                className={cn(
                  "bg-primary text-primary-foreground grid size-4 place-items-center rounded-full transition-[opacity,transform]",
                  chosen ? "scale-100 opacity-100" : "scale-60 opacity-0",
                )}
              >
                <Check className="size-2.5" strokeWidth={3} />
              </span>
            </span>
          </button>
        );
      })}
    </div>
  );
}
