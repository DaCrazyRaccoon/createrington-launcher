import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button, cn, Tabs } from "@createrington/ui";
import { FolderOpen, RefreshCw } from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import { useToday } from "@/hooks/use-today";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import { BANNED_HINT } from "@/lib/mainAction";
import {
  backupMatches,
  worldMatches,
  type Backup,
  type WorldRow,
} from "@/lib/saves";
import { ClearButton } from "@/components/ui/clear-button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DataTableScroller } from "@/components/ui/data-table";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { Hint } from "@/components/ui/hint";
import { PagePanel } from "@/components/ui/page-panel";
import { SearchField } from "@/components/ui/search-field";
import { Count } from "@/components/ui/count";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { TitledPage } from "@/components/page-frame";
import { BackupItem } from "@/pages/modpack/saves/components/BackupItem";
import { RenameWorldDialog } from "@/pages/modpack/saves/components/RenameWorldDialog";
import {
  RestoreBackupDialog,
  type Restoring,
} from "@/pages/modpack/saves/components/RestoreBackupDialog";
import {
  CHANGING_HINT,
  LoadingRows,
  SaveRows,
} from "@/pages/modpack/saves/components/SaveRow";
import { WorldItem } from "@/pages/modpack/saves/components/WorldItem";

type SavesTab = "worlds" | "backups";

interface SaveDeletion {
  title: string;
  description: string;
  confirm: () => void;
}

interface SavesPageProps {
  instance: string;
  saves: Saves;
  action: MainAction;
  gameElsewhere: boolean;
  notice: ReactNode;
}

const PLAYING_HINT = "The game is running";
const BUSY_HINT = "The launcher is busy";
const COPIED_FOR_MS = 2000;

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start @min-[760px]:order-none @min-[760px]:ml-7 @min-[760px]:h-13 @min-[760px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[760px]:order-none @min-[760px]:ml-0 @min-[760px]:flex-none";

export function SavesPage({
  instance,
  saves,
  action,
  gameElsewhere,
  notice,
}: SavesPageProps) {
  const [tab, setTab] = useState<SavesTab>("worlds");
  const [search, setSearch] = useState("");
  const [backupsOf, setBackupsOf] = useState<WorldRow | null>(null);
  const [renaming, setRenaming] = useState<WorldRow | null>(null);
  const [deletion, setDeletion] = useState<SaveDeletion | null>(null);
  const [restoring, setRestoring] = useState<Restoring | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const copiedTimer = useRef<ReturnType<typeof setTimeout> | undefined>(
    undefined,
  );
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => () => clearTimeout(copiedTimer.current), []);
  const today = useToday();
  const now = new Date(today);
  const { worlds, backups, working } = saves;
  const loading = (worlds === null || backups === null) && !saves.failed;
  const allBackups = backups ?? [];
  const changing = Object.keys(working).length > 0;
  const locked = action.playing;
  const minecraft = action.game?.minecraftVersion ?? null;
  const worldAt = new Map((worlds ?? []).map((world) => [world.folder, world]));

  const shownWorlds = (worlds ?? []).filter((world) =>
    worldMatches(world, search),
  );
  const shownBackups = allBackups.filter(
    (backup) =>
      (backupsOf === null || backup.folder === backupsOf.folder) &&
      backupMatches(
        backup,
        search,
        backup.folder ? worldAt.get(backup.folder)?.name : undefined,
      ),
  );
  const changeReason = locked ? PLAYING_HINT : changing ? CHANGING_HINT : null;
  const playReason =
    action.playing || gameElsewhere
      ? PLAYING_HINT
      : action.busy
        ? BUSY_HINT
        : action.refusal === "banned"
          ? BANNED_HINT
          : changing
            ? CHANGING_HINT
            : null;
  const playLabel = action.busy ? "Play" : action.label;

  function changeTab(next: string) {
    setTab(next as SavesTab);
    setSearch("");
    setBackupsOf(null);
    scroller.current?.scrollTo({ top: 0 });
  }

  function changeSearch(next: string) {
    setSearch(next);
    scroller.current?.scrollTo({ top: 0 });
  }

  function showBackupsOf(world: WorldRow) {
    setTab("backups");
    setSearch("");
    setBackupsOf(world);
    scroller.current?.scrollTo({ top: 0 });
  }

  function copySeed(world: WorldRow) {
    if (!world.seed) return;
    navigator.clipboard
      .writeText(world.seed)
      .then(() => {
        setCopied(world.folder);
        clearTimeout(copiedTimer.current);
        copiedTimer.current = setTimeout(() => setCopied(null), COPIED_FOR_MS);
      })
      .catch(() => undefined);
  }

  function askDeleteWorld(world: WorldRow) {
    const count = allBackups.filter(
      (backup) => backup.folder === world.folder,
    ).length;
    setDeletion({
      title: `Delete ${world.name}?`,
      description:
        count === 0
          ? "The world goes to the recycle bin. It has no backup."
          : `The world goes to the recycle bin. Its ${count === 1 ? "backup stays" : `${count} backups stay`} in the backups folder.`,
      confirm: () => void saves.remove(world.folder),
    });
  }

  function askDeleteBackup(backup: Backup) {
    setDeletion({
      title: "Delete this backup?",
      description: `${backup.file} goes to the recycle bin.`,
      confirm: () => void saves.removeBackup(backup.file),
    });
  }

  const onWorlds = tab === "worlds";
  const rows = onWorlds ? shownWorlds : shownBackups;
  const total = onWorlds ? (worlds?.length ?? 0) : allBackups.length;

  return (
    <Tabs value={tab} className="contents" onValueChange={changeTab}>
      <TitledPage
        wraps
        header={
          <>
            <h1 className="text-base font-semibold">Saves</h1>
            <UnderlineTabsList className={TABS_SLOT}>
              <UnderlineTab value="worlds">
                Worlds
                {worlds !== null && <Count>{worlds.length}</Count>}
              </UnderlineTab>
              <UnderlineTab value="backups">
                Backups
                {backups !== null && <Count>{backups.length}</Count>}
              </UnderlineTab>
            </UnderlineTabsList>
            <div className="hidden flex-1 @min-[760px]:block" />
            <div className={TOOLS_SLOT}>
              {!onWorlds && backupsOf && (
                <span className="bg-secondary inline-flex h-8 max-w-56 min-w-0 shrink items-center gap-1 rounded-md pr-1 pl-2.5 text-[13px]">
                  <span className="truncate">Backups of {backupsOf.name}</span>
                  <ClearButton
                    label="Show every backup"
                    onClick={() => setBackupsOf(null)}
                  />
                </span>
              )}
              <SearchField
                value={search}
                label={onWorlds ? "Search the worlds" : "Search the backups"}
                className="flex-1 @min-[760px]:w-55 @min-[760px]:flex-none"
                onChange={changeSearch}
              />
              <Button
                variant="outline"
                size="sm"
                aria-label={
                  onWorlds ? "Open the saves folder" : "Open the backups folder"
                }
                onClick={() => saves.openFolder(!onWorlds)}
              >
                <FolderOpen />
                Files
              </Button>
              <Hint text="Refresh" side="bottom">
                <Button
                  variant="outline"
                  size="sm"
                  aria-label={
                    onWorlds ? "Refresh the worlds" : "Refresh the backups"
                  }
                  aria-disabled={saves.refreshing || undefined}
                  onClick={saves.refresh}
                >
                  <RefreshCw
                    className={cn(saves.refreshing && "animate-spin")}
                  />
                </Button>
              </Hint>
            </div>
          </>
        }
        notice={notice}
      >
        <PagePanel label="Saves">
          <DataTableScroller ref={scroller}>
            {saves.failed ? (
              <ErrorState error={saves.error} onRetry={saves.retry}>
                The worlds could not be read.
              </ErrorState>
            ) : loading ? (
              <LoadingRows />
            ) : total === 0 && onWorlds ? (
              <EmptyState title="No worlds yet">
                Create one in the game under Singleplayer. It shows up here the
                next time you open this page.
              </EmptyState>
            ) : total === 0 ? (
              <EmptyState title="No backups yet">
                Back up a world from its menu, or with Make Backup in the game's
                Edit World screen.
              </EmptyState>
            ) : rows.length === 0 && !onWorlds && backupsOf && !search ? (
              <EmptyState title={`No backups of ${backupsOf.name} yet`}>
                Back it up from its menu on the Worlds tab.
              </EmptyState>
            ) : rows.length === 0 ? (
              <EmptyState>Nothing matches.</EmptyState>
            ) : (
              <SaveRows>
                {onWorlds
                  ? shownWorlds.map((world) => (
                      <WorldItem
                        key={world.folder}
                        world={world}
                        instance={instance}
                        saves={saves}
                        backups={allBackups}
                        now={now}
                        minecraft={minecraft}
                        playLabel={playLabel}
                        playReason={playReason}
                        changeReason={changeReason}
                        copied={copied === world.folder}
                        onPlay={() => action.playWorld(world.folder)}
                        onShowBackups={() => showBackupsOf(world)}
                        onRename={() => setRenaming(world)}
                        onCopySeed={() => copySeed(world)}
                        onDelete={() => askDeleteWorld(world)}
                      />
                    ))
                  : shownBackups.map((backup) => (
                      <BackupItem
                        key={backup.file}
                        backup={backup}
                        world={
                          backup.folder
                            ? (worldAt.get(backup.folder) ?? null)
                            : null
                        }
                        saves={saves}
                        now={now}
                        changeReason={changeReason}
                        changing={changing}
                        onRestore={setRestoring}
                        onDelete={() => askDeleteBackup(backup)}
                      />
                    ))}
              </SaveRows>
            )}
          </DataTableScroller>
        </PagePanel>
      </TitledPage>
      <RenameWorldDialog
        world={renaming}
        onClose={() => setRenaming(null)}
        onRename={(folder, name) => void saves.rename(folder, name)}
      />
      <ConfirmDialog
        open={deletion !== null}
        title={deletion?.title}
        description={deletion?.description}
        confirmLabel="Delete"
        tone="destructive"
        onClose={() => setDeletion(null)}
        onConfirm={() => deletion?.confirm()}
      />
      <RestoreBackupDialog
        restoring={restoring}
        onClose={() => setRestoring(null)}
        onRestore={(file, how) => void saves.restore(file, how)}
      />
    </Tabs>
  );
}
