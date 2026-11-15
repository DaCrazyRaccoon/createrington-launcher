import { useCallback, useEffect, useRef, useState } from "react";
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
  worldSizes,
  type Backup,
  type Restore,
  type WorldRow,
} from "@/lib/saves";
import { showFailure } from "@/lib/toasts";

export type SaveWork = "backing-up" | "duplicating" | "restoring";

export interface Saves {
  worlds: WorldRow[] | null;
  backups: Backup[] | null;
  sizes: Record<string, number> | null;
  failed: boolean;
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
  const [worlds, setWorlds] = useState<WorldRow[] | null>(null);
  const [backups, setBackups] = useState<Backup[] | null>(null);
  const [sizes, setSizes] = useState<Record<string, number> | null>(null);
  const [failed, setFailed] = useState(false);
  const [working, setWorking] = useState<Record<string, SaveWork>>({});
  const [listing, setListing] = useState(false);
  const [round, setRound] = useState(0);
  const generation = useRef(0);

  const [wasPlaying, setWasPlaying] = useState(playing);
  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    setRound(round + 1);
  }
  const [seenInstance, setSeenInstance] = useState(instance);
  if (instance !== seenInstance) {
    setSeenInstance(instance);
    setWorlds(null);
    setBackups(null);
    setSizes(null);
    setFailed(false);
    setWorking({});
  }

  useEffect(() => {
    const of = ++generation.current;
    if (!active) return;
    Promise.all([listWorlds(instance), listBackups(instance)])
      .then(([listedWorlds, listedBackups]) => {
        if (of !== generation.current) return;
        setWorlds(listedWorlds);
        setBackups(listedBackups);
        setFailed(false);
        return worldSizes(instance)
          .then((measured) => {
            if (of === generation.current) setSizes(measured);
          })
          .catch(() => undefined);
      })
      .catch(() => {
        if (of !== generation.current) return;
        setFailed(true);
      })
      .finally(() => {
        if (of === generation.current) setListing(false);
      });
  }, [instance, active, round]);

  useEffect(() => {
    if (!active) return;
    const again = () => setRound((now) => now + 1);
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [active]);

  const retry = useCallback(() => {
    setFailed(false);
    setRound((now) => now + 1);
  }, []);

  const refresh = useCallback(() => {
    setListing(true);
    setRound((now) => now + 1);
  }, []);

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
      setRound((now) => now + 1);
    }
  }

  return {
    worlds,
    backups,
    sizes,
    failed,
    refreshing: listing,
    working,
    retry,
    refresh() {
      if (!listing) refresh();
    },
    backUp: (folder) =>
      change(worldKey(folder), "backing-up", () =>
        backUpWorld(instance, folder),
      ),
    restore: (file, how) =>
      change(backupKey(file), "restoring", () =>
        restoreBackup(instance, file, how),
      ),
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
