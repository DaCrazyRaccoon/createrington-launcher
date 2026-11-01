import { useCallback, useEffect, useRef, useState } from "react";
import {
  chooseSchematicFiles,
  deleteSchematic,
  importSchematics,
  listSchematics,
  openSchematicsFolder,
  revealSchematic,
  type SchematicRow,
} from "@/lib/schematics";
import { showFailure } from "@/lib/toasts";

export interface Schematics {
  rows: SchematicRow[] | null;
  failed: boolean;
  adding: boolean;
  retry: () => void;
  add: () => void;
  remove: (file: string) => Promise<boolean>;
  reveal: (file: string) => void;
  openFolder: () => void;
  reload: () => Promise<void>;
}

export function useSchematics(
  instance: string,
  active: boolean,
  playing: boolean,
): Schematics {
  const [rows, setRows] = useState<SchematicRow[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [adding, setAdding] = useState(false);
  const [round, setRound] = useState(0);
  const generation = useRef(0);

  const [wasPlaying, setWasPlaying] = useState(playing);
  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (!playing) setRound(round + 1);
  }
  const [seenInstance, setSeenInstance] = useState(instance);
  if (instance !== seenInstance) {
    setSeenInstance(instance);
    setRows(null);
    setFailed(false);
  }

  useEffect(() => {
    const of = ++generation.current;
    if (!active) return;
    listSchematics(instance)
      .then((listed) => {
        if (of !== generation.current) return;
        setRows(listed);
        setFailed(false);
      })
      .catch(() => {
        if (of !== generation.current) return;
        setFailed(true);
      });
  }, [instance, active, round]);

  const retry = useCallback(() => {
    setFailed(false);
    setRound((now) => now + 1);
  }, []);

  return {
    rows,
    failed,
    adding,
    retry,
    add() {
      if (adding) return;
      setAdding(true);
      chooseSchematicFiles()
        .then((paths) =>
          paths && paths.length > 0
            ? importSchematics(instance, paths).then(() => retry())
            : undefined,
        )
        .catch(showFailure)
        .finally(() => setAdding(false));
    },
    async remove(file) {
      try {
        await deleteSchematic(instance, file);
      } catch (error) {
        showFailure(error);
        return false;
      }
      setRows((now) => now?.filter((row) => row.file !== file) ?? now);
      return true;
    },
    reveal(file) {
      revealSchematic(instance, file).catch(showFailure);
    },
    async reload() {
      const of = ++generation.current;
      try {
        const listed = await listSchematics(instance);
        if (of !== generation.current) return;
        setRows(listed);
        setFailed(false);
      } catch (error) {
        showFailure(error);
      }
    },
    openFolder() {
      openSchematicsFolder(instance).catch(showFailure);
    },
  };
}
