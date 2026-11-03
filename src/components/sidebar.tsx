import { useRef, useState, type ComponentProps, type ReactNode } from "react";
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
  ArrowUp,
  ChevronsUpDown,
  CircleArrowUp,
  Download,
  DraftingCompass,
  Earth,
  ExternalLink,
  History,
  Images,
  LayoutGrid,
  LibraryBig,
  LogOut,
  Package,
  Play,
  Server,
  Settings,
  SlidersHorizontal,
  Square,
  type LucideIcon,
} from "lucide-react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { Library } from "@/pages/library/hooks/use-library";
import type { Profile } from "@/lib/auth";
import { isCutOff } from "@/lib/cutOff";
import { statusTone } from "@/lib/library";
import { BANNED_HINT, percent } from "@/lib/mainAction";
import type { Modpack } from "@/lib/modpack";
import { Hint } from "@/components/ui/hint";
import { InstanceMenu } from "@/components/instance-menu";
import { PlayerHead } from "@/components/player-head";
import { StatusDot } from "@/components/status-dot";
import { StillImage } from "@/components/ui/still-image";

const SECTIONS: { page: Page; label: string; icon: LucideIcon }[] = [
  { page: "overview", label: "Overview", icon: LayoutGrid },
  { page: "versions", label: "Versions", icon: History },
  { page: "contents", label: "Contents", icon: Package },
  { page: "saves", label: "Saves", icon: Earth },
  { page: "screenshots", label: "Screenshots", icon: Images },
  { page: "schematics", label: "Schematics", icon: DraftingCompass },
  { page: "options", label: "Options", icon: SlidersHorizontal },
];

interface SidebarProps {
  collapsed: boolean;
  instance: string;
  modpack: Modpack;
  action: MainAction;
  library: Library;
  navigation: Navigation;
  update: LauncherUpdate;
  profile: Profile;
  version: string | null;
  hidden: Page[];
  onToggle: () => void;
  onOpenInstance: (id: string) => void;
  onStop: () => void;
  onSignOut: () => void;
  onOpenSettings: () => void;
  onReleaseNotes?: () => void;
}

const PLAYING_HINT = "The game is running";
const NEWER_NOTE = "Update available";

function actionIcon(action: MainAction) {
  if (action.playing) return <Square />;
  if (action.door === "apply") return <ExternalLink />;
  return action.action === "play" ? <Play /> : <Download />;
}

function instanceCount(library: Library): string {
  const count = library.entries?.length;
  if (count === undefined) return "";
  return count === 1 ? "1 instance" : `${count} instances`;
}

interface SidebarItemProps extends ComponentProps<"button"> {
  icon: ReactNode;
  label: string;
  hint?: string;
  note?: string;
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
  note,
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

  return (
    <Hint
      text={named}
      side="right"
      when={() =>
        collapsed || note !== undefined || isCutOff(labelText.current)
      }
    >
      <button
        type="button"
        aria-label={collapsed || note ? named : undefined}
        aria-disabled={disabled || undefined}
        aria-current={current ? "page" : undefined}
        className={cn(
          "text-muted-foreground hover:text-foreground focus-ring-inset flex w-full items-center gap-2.5 rounded-md text-left hover:bg-hover",
          section ? "min-h-9 px-1.5 py-0.5" : "min-h-11 p-1.5",
          current && "bg-selected text-foreground hover:bg-selected",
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
      </button>
    </Hint>
  );
}

function SidebarAction({
  action,
  collapsed,
  blocked,
  onStop,
}: Pick<SidebarProps, "action" | "collapsed" | "onStop"> & {
  blocked: boolean;
}) {
  if (action.working && action.progress) {
    const done = percent(action.progress);
    return (
      <div className="text-muted-foreground flex h-11 items-center justify-center gap-2 px-2 text-xs tabular-nums">
        {!collapsed && <Progress value={done} className="h-1.5 flex-1" />}
        <span>{done}%</span>
      </div>
    );
  }
  const banned = action.door === "banned";
  return (
    <Hint
      text={blocked ? PLAYING_HINT : banned ? BANNED_HINT : action.label}
      side="right"
      when={() => collapsed || blocked || banned}
    >
      <span className={cn("mb-1 flex flex-col", !collapsed && "mx-1.5")}>
        <Button
          tone={action.playing ? "destructive" : undefined}
          aria-label={collapsed ? action.label : undefined}
          aria-disabled={banned || undefined}
          className={cn(
            "h-10 text-lg",
            collapsed && "px-0",
            banned && "opacity-60",
          )}
          disabled={blocked || (action.busy && !action.playing)}
          onClick={action.playing ? onStop : banned ? undefined : action.run}
        >
          {!collapsed && action.label}
          {collapsed && actionIcon(action)}
        </Button>
      </span>
    </Hint>
  );
}

export function Sidebar({
  collapsed,
  instance,
  modpack,
  action,
  library,
  navigation,
  update,
  profile,
  version,
  hidden,
  onToggle,
  onOpenInstance,
  onStop,
  onSignOut,
  onOpenSettings,
  onReleaseNotes,
}: SidebarProps) {
  const offer = update.available;
  const modpackName = useRef<HTMLSpanElement>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const inLibrary = navigation.inLibrary;
  const headName = inLibrary ? "Library" : modpack.name;
  const blocked =
    library.playing !== null &&
    library.playing !== instance &&
    action.action === "play";

  function changeMenu(open: boolean) {
    setMenuOpen(open);
    if (open) library.refresh();
  }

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
        <InstanceMenu
          entries={library.entries}
          current={inLibrary ? null : instance}
          open={menuOpen}
          hint={headName}
          showHint={() => collapsed || isCutOff(modpackName.current)}
          onOpenChange={changeMenu}
          onOpen={onOpenInstance}
          onOpenLibrary={() => navigation.go("library")}
        >
          <button
            type="button"
            aria-label={collapsed ? headName : undefined}
            className={cn(
              "group/art focus-ring-inset flex min-h-11 w-full items-center gap-2.5 rounded-md px-1.5 py-1 text-left hover:bg-hover",
              menuOpen && "bg-selected hover:bg-selected",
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
                        tone={statusTone(
                          action.action,
                          action.busy,
                          action.behind,
                        )}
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
          </button>
        </InstanceMenu>
        {!inLibrary && (
          <SidebarAction
            action={action}
            collapsed={collapsed}
            blocked={blocked}
            onStop={onStop}
          />
        )}
      </div>

      {!inLibrary && (
        <nav
          aria-label="Sections of this modpack"
          className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto"
        >
          {SECTIONS.filter((section) => !hidden.includes(section.page)).map(
            (section) => {
              const newer = section.page === "versions" && action.behind;
              return (
                <SidebarItem
                  key={section.page}
                  section
                  icon={
                    newer && collapsed ? (
                      <ArrowUp className="text-primary size-[18px]" />
                    ) : (
                      <section.icon className="size-[18px]" />
                    )
                  }
                  label={section.label}
                  note={newer ? NEWER_NOTE : undefined}
                  current={navigation.page === section.page}
                  collapsed={collapsed}
                  trailing={
                    newer && (
                      <ArrowUp className="text-primary mr-1 size-4 shrink-0" />
                    )
                  }
                  onClick={() => navigation.go(section.page)}
                />
              );
            },
          )}
        </nav>
      )}

      {inLibrary && (
        <SidebarItem
          icon={<LibraryBig className="size-[18px]" />}
          label="Library"
          current={navigation.page === "library"}
          collapsed={collapsed}
          onClick={() => navigation.go("library")}
        />
      )}
      {!hidden.includes("servers") && (
        <SidebarItem
          icon={<Server className="size-[18px]" />}
          label="Servers"
          current={navigation.page === "servers"}
          collapsed={collapsed}
          onClick={() => navigation.go("servers")}
        />
      )}
      <SidebarItem
        icon={<Settings className="size-[18px]" />}
        label="Settings"
        collapsed={collapsed}
        onClick={onOpenSettings}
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
      {inLibrary && <div className="flex-1" />}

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
