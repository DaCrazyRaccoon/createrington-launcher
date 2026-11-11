import { cn } from "@createrington/ui";
import {
  ArrowUp,
  CircleArrowUp,
  DraftingCompass,
  Earth,
  History,
  Images,
  LayoutGrid,
  LibraryBig,
  Package,
  Server,
  Settings,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { Library } from "@/pages/library/hooks/use-library";
import type { Account, Profile } from "@/lib/auth";
import type { Modpack } from "@/lib/modpack";
import { AccountMenu } from "@/screens/components/sidebar/AccountMenu";
import { SidebarAction } from "@/screens/components/sidebar/SidebarAction";
import { SidebarHead } from "@/screens/components/sidebar/SidebarHead";
import { SidebarItem } from "@/screens/components/sidebar/SidebarItem";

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

const NEWER_NOTE = "Update available";

function updatesNote(count: number): string {
  return count === 1 ? "1 update available" : `${count} updates available`;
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
  const inLibrary = navigation.inLibrary;
  const blocked =
    library.playing !== null &&
    library.playing !== instance &&
    action.action === "play";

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
        <SidebarHead
          collapsed={collapsed}
          instance={instance}
          inLibrary={inLibrary}
          modpack={modpack}
          action={action}
          library={library}
          onOpenInstance={onOpenInstance}
          onOpenLibrary={() => navigation.go("library")}
        />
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
          label={offer.manual ? "Download the update" : "Update the launcher"}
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

      <AccountMenu
        collapsed={collapsed}
        profile={profile}
        accounts={accounts}
        downloading={downloading}
        version={version}
        onSwitch={onSwitch}
        onSignOut={onSignOut}
        onReleaseNotes={onReleaseNotes}
      />
    </aside>
  );
}
