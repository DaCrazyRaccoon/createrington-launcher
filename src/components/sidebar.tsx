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
import { samePlayer, type Account, type Profile } from "@/lib/auth";
import { isCutOff } from "@/lib/cutOff";
import { statusTone } from "@/lib/library";
import { BANNED_HINT, percent } from "@/lib/mainAction";
import type { Modpack } from "@/lib/modpack";
import { Hint } from "@/components/ui/hint";
import { InstanceMenu } from "@/components/instance-menu";
import { PlayerHead } from "@/components/player-head";
import { StatusDot } from "@/components/status-dot";
import { NavItem } from "@/components/ui/nav-item";
import { Pill } from "@/components/ui/pill";
import { Row } from "@/components/ui/row";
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
  accounts: Account[];
  downloading: boolean;
  version: string | null;
  hidden: Page[];
  contentUpdates: number;
  onToggle: () => void;
  onOpenInstance: (id: string) => void;
  onStop: () => void;
  onSwitch: (account: string) => void;
  onSignOut: () => void;
  onOpenSettings: () => void;
  onReleaseNotes?: () => void;
}

const PLAYING_HINT = "The game is running";
const SWITCH_WAITS = "Wait for the downloads to finish";
const NEWER_NOTE = "Update available";
const OFFLINE = "Offline";

function updatesNote(count: number): string {
  return count === 1 ? "1 update available" : `${count} updates available`;
}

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
      <NavItem
        aria-label={collapsed || note ? named : undefined}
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
          disabled={
            blocked || (action.busy && !action.playing) || action.backingUp
          }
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
  accounts,
  downloading,
  version,
  hidden,
  contentUpdates,
  onToggle,
  onOpenInstance,
  onStop,
  onSwitch,
  onSignOut,
  onOpenSettings,
  onReleaseNotes,
}: SidebarProps) {
  const offer = update.available;
  const others = accounts.filter(
    (account) => !samePlayer(account.uuid, profile.uuid),
  );
  const handsOver = downloading && others.length > 0;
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
        <span className="absolute inset-y-0 left-[3px] w-0.5 outline-1 -outline-offset-1 outline-transparent group-hover:bg-selected group-focus-visible:outline-focus" />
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
          </Row>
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
          aria-label="Sections of this instance"
          className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto"
        >
          {SECTIONS.filter((section) => !hidden.includes(section.page)).map(
            (section) => {
              const note =
                section.page === "versions" && action.behind
                  ? NEWER_NOTE
                  : section.page === "contents" && contentUpdates > 0
                    ? updatesNote(contentUpdates)
                    : undefined;
              const newer = note !== undefined;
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
                  note={note}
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
            note={collapsed && profile.offline ? OFFLINE : undefined}
            collapsed={collapsed}
            trailing={
              <>
                {profile.offline && <Pill tone="neutral">{OFFLINE}</Pill>}
                <ChevronsUpDown className="mr-1 size-4 shrink-0" />
              </>
            }
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="start" className="min-w-52">
          {others.map((account) => (
            <Hint
              key={account.uuid}
              text={SWITCH_WAITS}
              side="right"
              when={() => downloading}
            >
              <DropdownMenuItem
                aria-disabled={downloading}
                className="aria-disabled:cursor-default aria-disabled:opacity-50"
                onSelect={(event) => {
                  if (downloading) event.preventDefault();
                  else onSwitch(account.uuid);
                }}
              >
                <PlayerHead
                  skinUrl={account.skinUrl}
                  className="size-4 rounded-[2px]"
                />
                <span className="truncate">{account.name}</span>
              </DropdownMenuItem>
            </Hint>
          ))}
          {others.length > 0 && <DropdownMenuSeparator />}
          <Hint text={SWITCH_WAITS} side="right" when={() => handsOver}>
            <DropdownMenuItem
              aria-disabled={handsOver}
              className="aria-disabled:cursor-default aria-disabled:opacity-50"
              onSelect={(event) => {
                if (handsOver) event.preventDefault();
                else onSignOut();
              }}
            >
              <LogOut />
              Sign out
            </DropdownMenuItem>
          </Hint>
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
