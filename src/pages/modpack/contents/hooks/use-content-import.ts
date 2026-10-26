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
  clear: () => void;
  add: () => void;
  dismissFailure: () => void;
}

const READ_FAILURE = "The files could not be read.";
const ADD_FAILURE = "The files could not be added.";

function messageOf(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

export function useContentImport(
  instance: string,
  track: <T>(operation: Promise<T>) => Promise<T>,
  onAdded: () => void,
): ContentImport {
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

  const take = useCallback(
    (picked: string[]) => {
      const merged = [...new Set([...paths, ...picked])];
      const plan = ++plans.current;
      setPaths(merged);
      setFailure(null);
      setReading(true);
      planImport(instance, merged)
        .then((found) => {
          if (plans.current === plan) setFiles(found);
        })
        .catch((error: unknown) => {
          if (plans.current === plan) {
            setFailure(messageOf(error, READ_FAILURE));
          }
        })
        .finally(() => {
          if (plans.current === plan) setReading(false);
        });
    },
    [instance, paths],
  );

  const choose = useCallback(() => {
    chooseContentFiles()
      .then((chosen) => {
        if (chosen && chosen.length > 0) take(chosen);
      })
      .catch(() => setFailure(READ_FAILURE));
  }, [take]);

  const clear = useCallback(() => {
    plans.current += 1;
    setPaths([]);
    setFiles(null);
    setReading(false);
    setFailure(null);
  }, []);

  const add = useCallback(() => {
    if (adding || !files || !addsAny(files)) return;
    setAdding(true);
    setFailure(null);
    track(importFiles(instance, paths))
      .then(() => {
        if (mounted.current) onAdded();
      })
      .catch((error: unknown) => {
        if (mounted.current) setFailure(messageOf(error, ADD_FAILURE));
      })
      .finally(() => {
        if (mounted.current) setAdding(false);
      });
  }, [adding, files, track, instance, paths, onAdded]);

  const dismissFailure = useCallback(() => setFailure(null), []);

  return {
    files,
    reading,
    adding,
    failure,
    canAdd: files !== null && addsAny(files) && !reading,
    take,
    choose,
    clear,
    add,
    dismissFailure,
  };
}
