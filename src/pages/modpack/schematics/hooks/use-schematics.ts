import { useState } from "react";
import { useLoaded } from "@/hooks/use-loaded";
import { useStops } from "@/hooks/use-stops";
import {
  chooseSchematicFiles,
  deleteSchematic,
  importSchematics,
  listSchematics,
  openSchematicsFolder,
  revealSchematic,
  type SchematicRow,
} from "@/lib/schematics";
import { showFailure } from "@/components/toasts/show";

export interface Schematics {
  rows: SchematicRow[] | null;
  failed: boolean;
  error: unknown;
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
  const [adding, setAdding] = useState(false);
  const stops = useStops(playing);
  const list = useLoaded(() => listSchematics(instance), {
    key: instance,
    active,
    reloadOn: [stops],
  });

  return {
    rows: list.value,
    failed: list.failed,
    error: list.error,
    adding,
    retry: list.retry,
    add() {
      if (adding) return;
      setAdding(true);
      chooseSchematicFiles()
        .then((paths) =>
          paths && paths.length > 0
            ? importSchematics(instance, paths).then(() => list.retry())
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
      list.change((rows) => rows.filter((row) => row.file !== file));
      return true;
    },
    reveal(file) {
      revealSchematic(instance, file).catch(showFailure);
    },
    reload: list.reload,
    openFolder() {
      openSchematicsFolder(instance).catch(showFailure);
    },
  };
}
