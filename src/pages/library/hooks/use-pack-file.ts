import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { isFailure } from "@/lib/failure";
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

const READ_FAILURE = "The file could not be read.";
const ADD_FAILURE = "The modpack could not be added.";
const NOT_A_PACK = "This file is not a Modrinth modpack.";

function messageOf(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

export function usePackFile(
  active: boolean,
  onCreated: (instance: Instance) => Promise<void>,
): PackFile {
  const [path, setPath] = useState<string | null>(null);
  const [preview, setPreview] = useState<PackFilePreview | null>(null);
  const [reading, setReading] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [adding, setAdding] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const picks = useRef(0);

  const take = useCallback((chosen: string) => {
    const pick = ++picks.current;
    setFailure(null);
    if (!isPackFile(chosen)) {
      setPath(null);
      setPreview(null);
      setFailure(NOT_A_PACK);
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
        setFailure(messageOf(error, READ_FAILURE));
      })
      .finally(() => {
        if (picks.current === pick) setReading(false);
      });
  }, []);

  useEffect(() => {
    if (!active) return;
    let unlisten: (() => void) | null = null;
    let gone = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter") setDragging(true);
        else if (event.payload.type === "leave") setDragging(false);
        else if (event.payload.type === "drop") {
          setDragging(false);
          const dropped = event.payload.paths[0];
          if (dropped) take(dropped);
        }
      })
      .then((stop) => {
        if (gone) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      gone = true;
      unlisten?.();
      setDragging(false);
    };
  }, [active, take]);

  const choose = useCallback(() => {
    choosePackFile()
      .then((chosen) => {
        if (chosen) take(chosen);
      })
      .catch(() => setFailure(READ_FAILURE));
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
      .catch((error: unknown) => setFailure(messageOf(error, ADD_FAILURE)))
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
