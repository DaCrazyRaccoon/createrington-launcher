import { useCallback, useRef, useState } from "react";
import { i18n } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import { useFileDrop } from "@/hooks/use-file-drop";
import { failureText } from "@/lib/failure";
import type { Instance } from "@/lib/instances";
import {
  choosePackFile,
  importPackFile,
  isPackFile,
  peekPackFile,
  type PackFilePreview,
} from "@/lib/modpacks";

export interface PackFile {
  path: string | null;
  preview: PackFilePreview | null;
  reading: boolean;
  dragging: boolean;
  adding: boolean;
  failure: string | null;
  choose: () => void;
  clear: () => void;
  add: () => void;
  dismissFailure: () => void;
}

const READ_FAILURE = msg`Could not read the file.`;
const ADD_FAILURE = msg`Could not import the modpack.`;
const NOT_A_PACK = msg`This file is not a modpack.`;

export function usePackFile(
  active: boolean,
  onCreated: (instance: Instance) => Promise<void>,
): PackFile {
  const [path, setPath] = useState<string | null>(null);
  const [preview, setPreview] = useState<PackFilePreview | null>(null);
  const [reading, setReading] = useState(false);
  const [adding, setAdding] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const picks = useRef(0);

  const take = useCallback((chosen: string) => {
    const pick = ++picks.current;
    setFailure(null);
    if (!isPackFile(chosen)) {
      setPath(null);
      setPreview(null);
      setFailure(i18n._(NOT_A_PACK));
      return;
    }
    setPath(chosen);
    setPreview(null);
    setReading(true);
    peekPackFile(chosen)
      .then((found) => {
        if (picks.current !== pick) return;
        setPreview(found);
      })
      .catch((error: unknown) => {
        if (picks.current !== pick) return;
        setPath(null);
        setFailure(failureText(error, i18n._(READ_FAILURE)));
      })
      .finally(() => {
        if (picks.current === pick) setReading(false);
      });
  }, []);

  const dragging = useFileDrop(active, ([dropped]) => {
    if (dropped) take(dropped);
  });

  const choose = useCallback(() => {
    choosePackFile()
      .then((chosen) => {
        if (chosen) take(chosen);
      })
      .catch(() => setFailure(i18n._(READ_FAILURE)));
  }, [take]);

  const clear = useCallback(() => {
    picks.current += 1;
    setPath(null);
    setPreview(null);
    setReading(false);
    setFailure(null);
  }, []);

  const add = useCallback(() => {
    if (!path || adding) return;
    setAdding(true);
    setFailure(null);
    importPackFile(path)
      .then((instance) => onCreated(instance))
      .catch((error: unknown) =>
        setFailure(failureText(error, i18n._(ADD_FAILURE))),
      )
      .finally(() => setAdding(false));
  }, [path, adding, onCreated]);

  const dismissFailure = useCallback(() => setFailure(null), []);

  return {
    path,
    preview,
    reading,
    dragging,
    adding,
    failure,
    choose,
    clear,
    add,
    dismissFailure,
  };
}
