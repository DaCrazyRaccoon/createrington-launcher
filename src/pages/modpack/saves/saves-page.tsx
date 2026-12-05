import { i18n } from "@lingui/core";
import { plural, t } from "@lingui/core/macro";
import { useRef, useState, type ReactNode } from "react";
import { Button, cn } from "@createrington/ui";
import { FolderOpen, RefreshCw } from "lucide-react";
import { useCopied } from "@/hooks/use-copied";
import type { MainAction } from "@/hooks/use-main-action";
import { useToday } from "@/hooks/use-today";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import { BANNED_HINT, BUSY_HINT, PLAYING_HINT } from "@/lib/main-action";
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
import { Tabs, UnderlineTab } from "@/components/ui/tabs";
import { TabbedHeader, TitledPage } from "@/components/page-frame";
import { BackupItem } from "@/pages/modpack/saves/components/backup-item";
import { RenameWorldDialog } from "@/pages/modpack/saves/components/rename-world-dialog";
import {
  RestoreBackupDialog,
  type Restoring,
} from "@/pages/modpack/saves/components/restore-backup-dialog";
import {
  CHANGING_HINT,
  LoadingRows,
  SaveRows,
} from "@/pages/modpack/saves/components/save-row";
import { WorldItem } from "@/pages/modpack/saves/components/world-item";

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
  const { copied, flash } = useCopied();
  const scroller = useRef<HTMLDivElement>(null);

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
  const changeReason = locked
    ? i18n._(PLAYING_HINT)
    : changing
      ? i18n._(CHANGING_HINT)
      : null;
  const playReason =
    action.playing || gameElsewhere
      ? i18n._(PLAYING_HINT)
      : action.busy
        ? i18n._(BUSY_HINT)
        : action.refusal === "banned"
          ? i18n._(BANNED_HINT)
          : changing
            ? i18n._(CHANGING_HINT)
            : null;
  const playLabel = action.busy ? t`Play` : action.label;
  const backupsOfName = backupsOf?.name ?? "";

  function changeTab(next: SavesTab) {
    setTab(next);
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
      .then(() => flash(world.folder))
      .catch(() => undefined);
  }

  function askDeleteWorld(world: WorldRow) {
    const count = allBackups.filter(
      (backup) => backup.folder === world.folder,
    ).length;
    const worldName = world.name;
    setDeletion({
      title: t`Delete ${worldName}?`,
      description:
        count === 0
          ? t`The world is moved to the recycle bin. It has no backup.`
          : plural(count, {
              one: "The world is moved to the recycle bin. Its backup is kept.",
              other:
                "The world is moved to the recycle bin. Its # backups are kept.",
            }),
      confirm: () => void saves.remove(world.folder),
    });
  }

  function askDeleteBackup(backup: Backup) {
    const file = backup.file;
    setDeletion({
      title: t`Delete backup?`,
      description: t`${file} is moved to the recycle bin.`,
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
          <TabbedHeader
            title={t`Saves`}
            oneRowFrom={760}
            tabs={
              <>
                <UnderlineTab value="worlds">
                  {t`Worlds`}
                  {worlds !== null && <Count>{worlds.length}</Count>}
                </UnderlineTab>
                <UnderlineTab value="backups">
                  {t`Backups`}
                  {backups !== null && <Count>{backups.length}</Count>}
                </UnderlineTab>
              </>
            }
          >
            {!onWorlds && backupsOf && (
              <span className="bg-secondary inline-flex h-8 max-w-56 min-w-0 shrink items-center gap-1 rounded-md pr-1 pl-2.5 text-[13px]">
                <span className="truncate">{t`Backups of ${backupsOfName}`}</span>
                <ClearButton
                  label={t`Show every backup`}
                  onClick={() => setBackupsOf(null)}
                />
              </span>
            )}
            <SearchField
              value={search}
              label={onWorlds ? t`Search the worlds` : t`Search the backups`}
              className="flex-1 @min-[760px]:w-55 @min-[760px]:flex-none"
              onChange={changeSearch}
            />
            <Button
              variant="outline"
              size="sm"
              aria-label={
                onWorlds ? t`Open the saves folder` : t`Open the backups folder`
              }
              onClick={() => saves.openFolder(!onWorlds)}
            >
              <FolderOpen />
              {t({
                message: "Files",
                comment: "Button: opens the saves or backups folder",
              })}
            </Button>
            <Hint text={t`Refresh`} side="bottom">
              <Button
                variant="outline"
                size="sm"
                aria-label={
                  onWorlds ? t`Refresh the worlds` : t`Refresh the backups`
                }
                aria-disabled={saves.refreshing || undefined}
                onClick={saves.refresh}
              >
                <RefreshCw className={cn(saves.refreshing && "animate-spin")} />
              </Button>
            </Hint>
          </TabbedHeader>
        }
        notice={notice}
      >
        <PagePanel label={t`Saves`}>
          <DataTableScroller ref={scroller}>
            {saves.failed ? (
              <ErrorState error={saves.error} onRetry={saves.retry}>
                {t`Could not load the worlds.`}
              </ErrorState>
            ) : loading ? (
              <LoadingRows />
            ) : total === 0 && onWorlds ? (
              <EmptyState title={t`No worlds yet`}>
                {t`Create one in the game under Singleplayer.`}
              </EmptyState>
            ) : total === 0 ? (
              <EmptyState title={t`No backups yet`}>
                {t`Back up a world from its menu, or with Make Backup in the game.`}
              </EmptyState>
            ) : rows.length === 0 && !onWorlds && backupsOf && !search ? (
              <EmptyState title={t`No backups of ${backupsOfName} yet`}>
                {t`Back it up from its menu in Worlds.`}
              </EmptyState>
            ) : rows.length === 0 ? (
              <EmptyState>{t`No results`}</EmptyState>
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
        confirmLabel={t`Delete`}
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
