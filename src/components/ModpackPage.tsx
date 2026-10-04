import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import type { MainAction } from "../hooks/use-main-action";
import type { Navigation, Page } from "../hooks/use-navigation";
import type { Releases } from "../hooks/use-releases";
import type { Modpack } from "../lib/modpack";
import { ActionBar } from "./ActionBar";
import { VersionsTab } from "./VersionsTab";

interface ModpackPageProps {
  modpack: Modpack;
  action: MainAction;
  navigation: Navigation;
  releases: Releases;
  notice: ReactNode;
}

const TABS: { page: Page; label: string }[] = [
  { page: "play", label: "Play" },
  { page: "versions", label: "Versions" },
];

export function ModpackPage({
  modpack,
  action,
  navigation,
  releases,
  notice,
}: ModpackPageProps) {
  const onVersions = navigation.page === "versions";

  return (
    <main className="relative flex min-w-0 flex-1 flex-col overflow-hidden text-sm">
      <img
        src={modpack.picture}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover"
      />
      <div
        className={cn(
          "absolute inset-0",
          onVersions ? "bg-background/82" : "picture-shade",
        )}
      />

      <nav
        aria-label="Sections of this modpack"
        className="relative flex h-14 shrink-0 items-center gap-5 px-6"
      >
        {TABS.map((tab) => (
          <button
            key={tab.page}
            type="button"
            aria-current={navigation.page === tab.page ? "page" : undefined}
            className={cn(
              "flex h-14 items-center border-y-2 border-transparent px-0.5 font-medium",
              navigation.page === tab.page
                ? "border-b-primary"
                : "text-muted-foreground hover:text-foreground",
            )}
            onClick={() => navigation.go(tab.page)}
          >
            {tab.label}
          </button>
        ))}
      </nav>

      {onVersions ? (
        <>
          <VersionsTab action={action} list={releases} />
          <div className="border-border relative flex shrink-0 justify-end border-t px-6 py-4 empty:hidden">
            {notice}
          </div>
        </>
      ) : (
        <div className="relative flex min-h-0 flex-1 items-end justify-between gap-6 px-6 pb-5">
          <img
            src={modpack.wordmark}
            alt={`Minecraft ${modpack.name}`}
            draggable={false}
            className="w-[27vw] max-w-75 min-w-0"
          />
          {notice}
        </div>
      )}

      <ActionBar action={action} />
    </main>
  );
}
