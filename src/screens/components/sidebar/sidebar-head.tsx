import { plural, t } from "@lingui/core/macro";
import { useRef, useState } from "react";
import { cn } from "@createrington/ui";
import { ChevronsUpDown, LibraryBig } from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Library } from "@/pages/library/hooks/use-library";
import { isCutOff } from "@/lib/cut-off";
import { statusTone } from "@/lib/library";
import type { Modpack } from "@/lib/modpack";
import { InstanceMenu } from "@/screens/components/sidebar/instance-menu";
import { StatusDot } from "@/components/status-dot";
import { Row } from "@/components/ui/row";
import { StillImage } from "@/components/ui/still-image";

interface SidebarHeadProps {
  collapsed: boolean;
  instance: string;
  inLibrary: boolean;
  modpack: Modpack;
  action: MainAction;
  library: Library;
  onOpenInstance: (id: string) => void;
  onOpenLibrary: () => void;
}

function instanceCount(library: Library): string {
  const count = library.entries?.length;
  if (count === undefined) return "";
  return plural(count, { one: "# instance", other: "# instances" });
}

export function SidebarHead({
  collapsed,
  instance,
  inLibrary,
  modpack,
  action,
  library,
  onOpenInstance,
  onOpenLibrary,
}: SidebarHeadProps) {
  const modpackName = useRef<HTMLSpanElement>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const headName = inLibrary ? t`Library` : modpack.name;

  function changeMenu(open: boolean) {
    setMenuOpen(open);
    if (open) library.refresh();
  }

  return (
    <InstanceMenu
      entries={library.entries}
      current={inLibrary ? null : instance}
      open={menuOpen}
      hint={headName}
      showHint={() => collapsed || isCutOff(modpackName.current)}
      onOpenChange={changeMenu}
      onOpen={onOpenInstance}
      onOpenLibrary={onOpenLibrary}
    >
      <Row
        aria-label={collapsed ? headName : undefined}
        selected={menuOpen}
        className={cn(
          "group/art min-h-11 w-full gap-2.5 px-1.5 py-1",
          collapsed && "justify-center px-0",
        )}
      >
        {inLibrary ? (
          <span className="bg-secondary grid size-9 shrink-0 place-items-center rounded-md">
            <LibraryBig className="size-[18px]" />
          </span>
        ) : (
          <StillImage
            src={modpack.icon}
            alt=""
            draggable={false}
            className="size-9 shrink-0 rounded-md object-cover"
          />
        )}
        {!collapsed && (
          <>
            <span className="min-w-0 flex-1 leading-tight">
              <span
                ref={modpackName}
                className="block truncate text-sm font-semibold"
              >
                {headName}
              </span>
              {inLibrary ? (
                <span className="text-muted-foreground block truncate text-xs">
                  {instanceCount(library)}
                </span>
              ) : action.summary ? (
                <span className="text-muted-foreground flex items-center gap-1.5 text-xs">
                  <StatusDot
                    tone={statusTone(action.action, action.busy, action.behind)}
                  />
                  <span className="truncate">{action.summary}</span>
                </span>
              ) : (
                <span className="block text-xs">&nbsp;</span>
              )}
            </span>
            <ChevronsUpDown className="text-muted-foreground mr-1 size-4 shrink-0" />
          </>
        )}
      </Row>
    </InstanceMenu>
  );
}
