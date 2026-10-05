import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import type { LogShare } from "../hooks/use-log-share";
import type { MainAction } from "../hooks/use-main-action";
import type { Memory } from "../hooks/use-memory";
import type { Navigation, Page } from "../hooks/use-navigation";
import type { Releases } from "../hooks/use-releases";
import type { Modpack } from "../lib/modpack";
import { ActionBar } from "./ActionBar";
import { OptionsPage } from "./OptionsPage";
import { VersionsTab } from "./VersionsTab";

interface ModpackPageProps {
  modpack: Modpack;
  action: MainAction;
  navigation: Navigation;
  releases: Releases;
  memory: Memory;
  share: LogShare;
  notice: ReactNode;
}

const TITLES: Record<Exclude<Page, "overview">, string> = {
  versions: "Versions",
  options: "Options",
};

export function ModpackPage({
  modpack,
  action,
  navigation,
  releases,
  memory,
  share,
  notice,
}: ModpackPageProps) {
  const page = navigation.page;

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
          page === "overview" ? "picture-shade" : "bg-background/82",
        )}
      />

      {page === "overview" ? (
        <>
          <div className="relative flex min-h-0 flex-1 items-end justify-between gap-6 px-6 pb-5">
            <div className="flex min-w-0 flex-col gap-3.5">
              <img
                src={modpack.wordmark}
                alt={`Minecraft ${modpack.name}`}
                draggable={false}
                className="w-[27vw] max-w-75 min-w-0"
              />
              {!action.working && (
                <p className="text-muted-foreground flex flex-wrap gap-x-2 text-[13px] tabular-nums">
                  <span className="text-foreground font-medium">
                    {action.line.title}
                  </span>
                  {action.line.text}
                </p>
              )}
            </div>
            {notice}
          </div>
          <ActionBar action={action} />
        </>
      ) : (
        <>
          <header className="relative flex h-13 shrink-0 items-center px-6">
            <h1 className="text-base font-semibold">{TITLES[page]}</h1>
          </header>
          {page === "versions" ? (
            <VersionsTab action={action} list={releases} />
          ) : (
            <OptionsPage
              modpack={modpack}
              action={action}
              memory={memory}
              share={share}
              onWorkStarted={() => navigation.go("overview")}
            />
          )}
          <div className="border-border relative flex shrink-0 justify-end border-t px-6 py-4 empty:hidden">
            {notice}
          </div>
        </>
      )}
    </main>
  );
}
