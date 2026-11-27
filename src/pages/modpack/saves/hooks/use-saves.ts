import { useEffect, useState } from "react";
import { useLoaded } from "@/hooks/use-loaded";
import {
  backUpWorld,
  deleteBackup,
  deleteWorld,
  duplicateWorld,
  listBackups,
  listWorlds,
  openSavesFolder,
  openWorldFolder,
  renameWorld,
  restoreBackup,
  revealBackup,
  getWorldSizes,
  type Backup,
  type Restore,
  type WorldRow,
} from "@/lib/saves";
import { showFailure } from "@/components/toasts/show";

export type SaveWork = "backing-up" | "duplicating" | "restoring";

export interface Saves {
  worlds: WorldRow[] | null;
  backups: Backup[] | null;
  sizes: Record<string, number> | null;
  failed: boolean;
  error: unknown;
  refreshing: boolean;
  working: Record<string, SaveWork>;
  retry: () => void;
  refresh: () => void;
  backUp: (folder: string) => Promise<boolean>;
  restore: (file: string, how: Restore) => Promise<boolean>;
  duplicate: (folder: string) => Promise<boolean>;
  rename: (folder: string, name: string) => Promise<boolean>;
  remove: (folder: string) => Promise<boolean>;
  removeBackup: (file: string) => Promise<boolean>;
  openWorld: (folder: string) => void;
  revealBackup: (file: string) => void;
  openFolder: (backups: boolean) => void;
}

export function worldKey(folder: string): string {
  return `world:${folder}`;
}

export function backupKey(file: string): string {
  return `backup:${file}`;
}

export function useSaves(
  instance: string,
  active: boolean,
  playing: boolean,
): Saves {
  const [working, setWorking] = useState<Record<string, SaveWork>>({});
  const [listing, setListing] = useState(false);
  const lists = useLoaded(
    () => Promise.all([listWorlds(instance), listBackups(instance)]),
    { key: instance, active, reloadOn: [playing] },
  );
  const sizes = useLoaded(() => getWorldSizes(instance), {
    key: instance,
    active: lists.value !== null,
    reloadOn: [lists.value],
  });
  const { reload } = lists;

  const [seenInstance, setSeenInstance] = useState(instance);
  if (instance !== seenInstance) {
    setSeenInstance(instance);
    setWorking({});
  }

  useEffect(() => {
    if (!active) return;
    const again = () => void reload();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [active, reload]);

  async function change(
    key: string | null,
    work: SaveWork | null,
    run: () => Promise<unknown>,
  ): Promise<boolean> {
    if (key && work) setWorking((now) => ({ ...now, [key]: work }));
    try {
      await run();
      return true;
    } catch (error) {
      showFailure(error);
      return false;
    } finally {
      if (key) {
        setWorking((now) => {
          const rest = { ...now };
          delete rest[key];
          return rest;
        });
      }
      void reload();
    }
  }

  return {
    worlds: lists.value?.[0] ?? null,
    backups: lists.value?.[1] ?? null,
    sizes: sizes.value,
    failed: lists.failed,
    error: lists.error,
    refreshing: listing,
    working,
    retry: lists.retry,
    refresh() {
      if (listing) return;
      setListing(true);
      void reload().then(() => setListing(false));
    },
    backUp: (folder) =>
      change(worldKey(folder), "backing-up", () =>
        backUpWorld(instance, folder),
      ),
    restore: (file, how) =>
      change(backupKey(file), "restoring", async () => {
        const restored = await restoreBackup(instance, file, how);
        if (restored.replacedStays !== undefined) {
          showFailure(restored.replacedStays);
        }
      }),
    duplicate: (folder) =>
      change(worldKey(folder), "duplicating", () =>
        duplicateWorld(instance, folder),
      ),
    rename: (folder, name) =>
      change(null, null, () => renameWorld(instance, folder, name)),
    remove: (folder) => change(null, null, () => deleteWorld(instance, folder)),
    removeBackup: (file) =>
      change(null, null, () => deleteBackup(instance, file)),
    openWorld(folder) {
      openWorldFolder(instance, folder).catch(showFailure);
    },
    revealBackup(file) {
      revealBackup(instance, file).catch(showFailure);
    },
    openFolder(inBackups) {
      openSavesFolder(instance, inBackups).catch(showFailure);
    },
  };
}
