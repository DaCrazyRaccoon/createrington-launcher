import { useCallback, useEffect, useRef, useState } from "react";
import {
  addsAny,
  chooseContentFiles,
  importFiles,
  planImport,
  type ImportFile,
} from "@/lib/contentImport";
import { isFailure } from "@/lib/failure";

export interface ContentImport {
  files: ImportFile[] | null;
  reading: boolean;
  adding: boolean;
  failure: string | null;
  canAdd: boolean;
  take: (paths: string[]) => void;
  choose: () => void;
  add: () => void;
  dismissFailure: () => void;
}

const READ_FAILURE = "The files could not be read.";
const ADD_FAILURE = "The files could not be added.";

function messageOf(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

export interface ContentImportInput {
  instance: string;
  track: <T>(operation: Promise<T>) => Promise<T>;
  onReload: () => void;
  onAdded: () => void;
}

export function useContentImport({
  instance,
  track,
  onReload,
  onAdded,
}: ContentImportInput): ContentImport {
  const [paths, setPaths] = useState<string[]>([]);
  const [files, setFiles] = useState<ImportFile[] | null>(null);
  const [reading, setReading] = useState(false);
  const [adding, setAdding] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const plans = useRef(0);
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const plan = useCallback(
    (planned: string[]) => {
      const turn = ++plans.current;
      setPaths(planned);
      setReading(true);
      planImport(instance, planned)
        .then((found) => {
          if (plans.current === turn) setFiles(found);
        })
        .catch((error: unknown) => {
          if (plans.current === turn) {
            setFailure(messageOf(error, READ_FAILURE));
          }
        })
        .finally(() => {
          if (plans.current === turn) setReading(false);
        });
    },
    [instance],
  );

  const take = useCallback(
    (picked: string[]) => {
      if (adding) return;
      setFailure(null);
      plan([...new Set([...paths, ...picked])]);
    },
    [adding, paths, plan],
  );

  const choose = useCallback(() => {
    chooseContentFiles()
      .then((chosen) => {
        if (chosen && chosen.length > 0) take(chosen);
      })
      .catch(() => setFailure(READ_FAILURE));
  }, [take]);

  const add = useCallback(() => {
    if (adding || !files || !addsAny(files)) return;
    setAdding(true);
    setFailure(null);
    track(importFiles(instance, paths))
      .then(() => {
        if (mounted.current) onAdded();
      })
      .catch((error: unknown) => {
        onReload();
        if (!mounted.current) return;
        setFailure(messageOf(error, ADD_FAILURE));
        plan(paths);
      })
      .finally(() => {
        if (mounted.current) setAdding(false);
      });
  }, [adding, files, track, instance, paths, onAdded, onReload, plan]);

  const dismissFailure = useCallback(() => setFailure(null), []);

  return {
    files,
    reading,
    adding,
    failure,
    canAdd: files !== null && addsAny(files) && !reading,
    take,
    choose,
    add,
    dismissFailure,
  };
}
