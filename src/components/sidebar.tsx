import { useRef, type ComponentProps, type ReactNode } from "react";
import {
  Button,
  cn,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Progress,
} from "@createrington/ui";
import {
  ChevronsUpDown,
  CircleArrowUp,
  Download,
  History,
  Images,
  LayoutGrid,
  LogOut,
  Package,
  Play,
  Server,
  Settings,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { Profile } from "@/lib/auth";
import { isCutOff } from "@/lib/cutOff";
import { percent } from "@/lib/mainAction";
import type { Modpack } from "@/lib/modpack";
import { Hint } from "@/components/ui/hint";
import { PlayerHead } from "@/components/player-head";

const SECTIONS: { page: Page; label: string; icon: LucideIcon }[] = [
  { page: "overview", label: "Overview", icon: LayoutGrid },
  { page: "versions", label: "Versions", icon: History },
  { page: "contents", label: "Contents", icon: Package },
  { page: "screenshots", label: "Screenshots", icon: Images },
  { page: "options", label: "Options", icon: SlidersHorizontal },
];

interface SidebarProps {
  collapsed: boolean;
  modpack: Modpack;
  action: MainAction;
  navigation: Navigation;
  update: LauncherUpdate;
  profile: Profile;
  version: string | null;
  onToggle: () => void;
  onSignOut: () => void;
  onReleaseNotes?: () => void;
}

function statusDot(action: MainAction): string {
  if (action.busy || action.action === "update") return "bg-primary";
  if (action.action === "install") return "bg-muted-foreground";
  return "bg-success";
}

interface SidebarItemProps extends ComponentProps<"button"> {
  icon: ReactNode;
  label: string;
  hint?: string;
  failed?: boolean;
  section?: boolean;
  current?: boolean;
  collapsed: boolean;
  trailing?: ReactNode;
}

function SidebarItem({
  icon,
  label,
  hint,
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

  return (
    <Hint
      text={hint ? `${label}: ${hint}` : label}
      side="right"
      when={() => collapsed || isCutOff(labelText.current)}
    >
      <button
        type="button"
        aria-label={collapsed ? label : undefined}
        aria-disabled={disabled || undefined}
        aria-current={current ? "page" : undefined}
        className={cn(
          "text-muted-foreground hover:text-foreground flex w-full items-center gap-2.5 rounded-md text-left hover:bg-white/5",
          section ? "min-h-9 px-1.5 py-0.5" : "min-h-11 p-1.5",
          current && "bg-secondary text-foreground hover:bg-secondary",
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
                  "block truncate text-[13.5px]",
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
      </button>
    </Hint>
  );
}

function SidebarAction({
  action,
  collapsed,
}: Pick<SidebarProps, "action" | "collapsed">) {
  if (action.working && action.progress) {
    const done = percent(action.progress);
    return (
      <div className="text-muted-foreground flex h-11 items-center justify-center gap-2 px-2 text-xs tabular-nums">
        {!collapsed && <Progress value={done} className="h-1.5 flex-1" />}
        <span>{done}%</span>
      </div>
    );
  }
  return (
    <Hint text={action.label} side="right" when={() => collapsed}>
      <span className={cn("mb-1 flex flex-col", !collapsed && "mx-1.5")}>
        <Button
          aria-label={collapsed ? action.label : undefined}
          className={cn("h-10 text-lg", collapsed && "px-0")}
          disabled={action.busy}
          onClick={action.run}
        >
          {!collapsed && action.label}
          {collapsed && (action.action === "play" ? <Play /> : <Download />)}
        </Button>
      </span>
    </Hint>
  );
}

export function Sidebar({
  collapsed,
  modpack,
  action,
  navigation,
  update,
  profile,
  version,
  onToggle,
  onSignOut,
  onReleaseNotes,
}: SidebarProps) {
  const offer = update.available;
  const modpackName = useRef<HTMLSpanElement>(null);

  return (
    <aside
      className={cn(
        "bg-sidebar border-border relative z-10 flex shrink-0 flex-col gap-0.5 border-r p-2 text-sm",
        collapsed ? "w-[57px]" : "w-54",
      )}
    >
      <button
        type="button"
        aria-label="Collapse or open the sidebar"
        className={cn(
          "group absolute inset-y-0 -right-[5px] z-10 w-[9px] focus-visible:outline-none",
          collapsed ? "cursor-e-resize" : "cursor-w-resize",
        )}
        onClick={onToggle}
      >
        <span className="group-focus-visible:bg-foreground absolute inset-y-0 left-[3px] w-0.5 group-hover:bg-white/15" />
      </button>

      <div className="mb-3.5 flex flex-col gap-2">
        <Hint
          text={modpack.name}
          side="right"
          when={() => collapsed || isCutOff(modpackName.current)}
        >
          <div
            className={cn(
              "flex min-h-11 items-center gap-2.5 px-1.5 pt-0.5",
              collapsed && "justify-center px-0",
            )}
          >
            <img
              src={modpack.icon}
              alt={collapsed ? modpack.name : ""}
              draggable={false}
              className="size-9 shrink-0 rounded-md object-cover"
            />
            {!collapsed && (
              <span className="min-w-0 leading-tight">
                <span
                  ref={modpackName}
                  className="block truncate text-sm font-semibold"
                >
                  {modpack.name}
                </span>
                {action.summary && (
                  <span className="text-muted-foreground flex items-center gap-1.5 text-xs">
                    <span
                      className={cn(
                        "size-1.5 shrink-0 rounded-full",
                        statusDot(action),
                      )}
                    />
                    {action.summary}
                  </span>
                )}
              </span>
            )}
          </div>
        </Hint>
        <SidebarAction action={action} collapsed={collapsed} />
      </div>

      <nav
        aria-label="Sections of this modpack"
        className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto"
      >
        {SECTIONS.map((section) => (
          <SidebarItem
            key={section.page}
            section
            icon={<section.icon className="size-[18px]" />}
            label={section.label}
            current={navigation.page === section.page}
            collapsed={collapsed}
            onClick={() => navigation.go(section.page)}
          />
        ))}
      </nav>

      <SidebarItem
        icon={<Server className="size-[18px]" />}
        label="Servers"
        current={navigation.page === "servers"}
        collapsed={collapsed}
        onClick={() => navigation.go("servers")}
      />
      <SidebarItem
        icon={<Settings className="size-[18px]" />}
        label="Settings"
        current={navigation.page === "settings"}
        collapsed={collapsed}
        onClick={() => navigation.go("settings")}
      />
      {offer && (
        <SidebarItem
          icon={
            <CircleArrowUp
              className={cn(
                "size-[18px]",
                offer.error ? "text-destructive" : "text-primary",
              )}
            />
          }
          label={
            offer.downloadUrl ? "Download the update" : "Update the launcher"
          }
          hint={
            offer.error ??
            (offer.installing ? "Updating" : `${offer.version} is available`)
          }
          failed={offer.error !== null}
          collapsed={collapsed}
          disabled={offer.installing}
          onClick={update.install}
        />
      )}

      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <SidebarItem
            icon={
              <PlayerHead
                skinUrl={profile.skinUrl}
                className="size-8 rounded-xs"
              />
            }
            label={profile.name}
            collapsed={collapsed}
            trailing={<ChevronsUpDown className="mr-1 size-4 shrink-0" />}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="start" className="min-w-44">
          <DropdownMenuItem onSelect={onSignOut}>
            <LogOut />
            Sign out
          </DropdownMenuItem>
          {version && (
            <>
              <DropdownMenuSeparator />
              {onReleaseNotes ? (
                <DropdownMenuItem
                  aria-label={`Release notes of version ${version}`}
                  className="text-muted-foreground focus:text-foreground justify-center py-1 text-[0.625rem] tabular-nums"
                  onSelect={onReleaseNotes}
                >
                  v{version}
                </DropdownMenuItem>
              ) : (
                <p className="text-muted-foreground py-1 text-center text-[0.625rem] tabular-nums">
                  v{version}
                </p>
              )}
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </aside>
  );
}
