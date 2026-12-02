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
  Shirt,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react";
import { i18n } from "@lingui/core";
import { plural, t } from "@lingui/core/macro";
import { useInstance } from "@/hooks/use-instance";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { Navigation } from "@/hooks/use-navigation";
import { SECTION_LABELS, SECTIONS, type ModpackSection } from "@/lib/sections";
import {
  failureOf,
  isBusy,
  isInstalling,
  isSaving,
  offerOf,
} from "@/lib/update";
import { useSidebar } from "@/screens/hooks/use-sidebar";
import { AccountMenu } from "@/screens/components/sidebar/account-menu";
import { SidebarAction } from "@/screens/components/sidebar/sidebar-action";
import { SidebarHead } from "@/screens/components/sidebar/sidebar-head";
import { SidebarItem } from "@/screens/components/sidebar/sidebar-item";

const SECTION_ICONS: Record<ModpackSection, LucideIcon> = {
  overview: LayoutGrid,
  versions: History,
  contents: Package,
  saves: Earth,
  screenshots: Images,
  schematics: DraftingCompass,
  options: SlidersHorizontal,
};

interface SidebarProps {
  navigation: Navigation;
  update: LauncherUpdate;
  version: string | null;
  onRun: () => void;
  onOpenInstance: (id: string) => void;
  onStop: () => void;
  onSignOut: () => void;
  onOpenSettings: () => void;
  onReleaseNotes?: () => void;
}

function updatesNote(count: number): string {
  return plural(count, {
    one: "# update available",
    other: "# updates available",
  });
}

export function Sidebar({
  navigation,
  update,
  version,
  onRun,
  onOpenInstance,
  onStop,
  onSignOut,
  onOpenSettings,
  onReleaseNotes,
}: SidebarProps) {
  const state = useInstance();
  const { modpack, action, library, session, hidden } = state;
  const { collapsed, toggle } = useSidebar();
  const instance = state.instance.id;
  const contentUpdates = state.updates.byPath.size;
  const offer = offerOf(update);
  const updateFailure = failureOf(offer);
  const inLibrary = navigation.inLibrary;
  const offeredVersion = offer?.version ?? "";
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
        aria-label={t`Collapse or open the sidebar`}
        className={cn(
          "group absolute inset-y-0 -right-[5px] z-10 w-[9px] focus-visible:outline-none",
          collapsed ? "cursor-e-resize" : "cursor-w-resize",
        )}
        onClick={toggle}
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
            action={{ ...action, run: onRun }}
            collapsed={collapsed}
            blocked={blocked}
            onStop={onStop}
          />
        )}
      </div>

      {!inLibrary && (
        <nav
          aria-label={t`Sections of this instance`}
          className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto"
        >
          {SECTIONS.filter((page) => !hidden.includes(page)).map((page) => {
            const Icon = SECTION_ICONS[page];
            const spokenNote =
              page === "versions" && action.behind
                ? t`Update available`
                : page === "contents" && contentUpdates > 0
                  ? updatesNote(contentUpdates)
                  : undefined;
            const newer = spokenNote !== undefined;
            return (
              <SidebarItem
                key={page}
                section
                icon={
                  newer && collapsed ? (
                    <ArrowUp className="text-primary size-[18px]" />
                  ) : (
                    <Icon className="size-[18px]" />
                  )
                }
                label={i18n._(SECTION_LABELS[page])}
                spokenNote={spokenNote}
                current={navigation.page === page}
                collapsed={collapsed}
                trailing={
                  newer && (
                    <ArrowUp className="text-primary mr-1 size-4 shrink-0" />
                  )
                }
                onClick={() => navigation.go(page)}
              />
            );
          })}
        </nav>
      )}

      {inLibrary && (
        <SidebarItem
          icon={<LibraryBig className="size-[18px]" />}
          label={t`Library`}
          current={navigation.page === "library"}
          collapsed={collapsed}
          onClick={() => navigation.go("library")}
        />
      )}
      {!hidden.includes("servers") && (
        <SidebarItem
          icon={<Server className="size-[18px]" />}
          label={t`Servers`}
          current={navigation.page === "servers"}
          collapsed={collapsed}
          onClick={() => navigation.go("servers")}
        />
      )}
      {inLibrary && (
        <SidebarItem
          icon={<Shirt className="size-[18px]" />}
          label={t`Skins`}
          current={navigation.page === "skins"}
          collapsed={collapsed}
          onClick={() => navigation.go("skins")}
        />
      )}
      <SidebarItem
        icon={<Settings className="size-[18px]" />}
        label={t`Settings`}
        collapsed={collapsed}
        onClick={onOpenSettings}
      />
      {offer && (
        <SidebarItem
          icon={
            <CircleArrowUp
              className={cn(
                "size-[18px]",
                updateFailure === null ? "text-primary" : "text-destructive",
              )}
            />
          }
          label={offer.manual ? t`Download update` : t`Update launcher`}
          hint={
            updateFailure ??
            (isInstalling(offer)
              ? t`Updating`
              : isSaving(offer)
                ? t`Downloading`
                : t`${offeredVersion} is available`)
          }
          failed={updateFailure !== null}
          collapsed={collapsed}
          disabled={isBusy(offer)}
          onClick={update.install}
        />
      )}
      {inLibrary && <div className="flex-1" />}

      <AccountMenu
        collapsed={collapsed}
        profile={state.profile}
        accounts={session.accounts}
        downloading={state.downloads.active.length > 0}
        version={version}
        onSwitch={session.switchTo}
        onSignOut={onSignOut}
        onReleaseNotes={onReleaseNotes}
      />
    </aside>
  );
}
