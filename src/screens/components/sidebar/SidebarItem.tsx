import { useRef, type ComponentProps, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import { isCutOff } from "@/lib/cutOff";
import { Hint } from "@/components/ui/hint";
import { NavItem } from "@/components/ui/nav-item";

interface SidebarItemProps extends ComponentProps<"button"> {
  icon: ReactNode;
  label: string;
  hint?: string;
  note?: string;
  spokenNote?: string;
  failed?: boolean;
  section?: boolean;
  current?: boolean;
  collapsed: boolean;
  trailing?: ReactNode;
}

export function SidebarItem({
  icon,
  label,
  hint,
  note,
  spokenNote,
  failed,
  section,
  current,
  collapsed,
  trailing,
  disabled,
  className,
  onClick,
  ...props
}: SidebarItemProps) {
  const labelText = useRef<HTMLSpanElement>(null);
  const extra = note ?? hint;
  const named = extra ? `${label}: ${extra}` : label;
  const spoken = spokenNote ? `${label}: ${spokenNote}` : named;

  return (
    <Hint
      text={named}
      side="right"
      when={() =>
        collapsed || note !== undefined || isCutOff(labelText.current)
      }
    >
      <NavItem
        aria-label={collapsed || note || spokenNote ? spoken : undefined}
        aria-disabled={disabled || undefined}
        aria-current={current ? "page" : undefined}
        current={current}
        className={cn(
          "h-auto font-normal",
          section ? "min-h-9 px-1.5 py-0.5" : "min-h-11 p-1.5",
          collapsed && "px-1",
          className,
        )}
        onClick={disabled ? undefined : onClick}
        {...props}
      >
        <span className="grid size-8 shrink-0 place-items-center">{icon}</span>
        {!collapsed && (
          <>
            <span className="min-w-0 flex-1 leading-tight">
              <span
                ref={labelText}
                className={cn(
                  "keep-descenders block truncate text-[13.5px]",
                  section && !current
                    ? "text-foreground/85"
                    : "text-foreground font-medium",
                )}
              >
                {label}
              </span>
              {hint && (
                <span
                  className={cn(
                    "block text-xs break-words",
                    failed ? "text-destructive" : "text-primary",
                  )}
                >
                  {hint}
                </span>
              )}
            </span>
            {trailing}
          </>
        )}
      </NavItem>
    </Hint>
  );
}
