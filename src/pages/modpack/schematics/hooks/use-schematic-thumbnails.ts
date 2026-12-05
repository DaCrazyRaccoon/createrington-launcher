import { useCallback, useEffect, useState } from "react";
import {
  keepSchematicThumbnail,
  viewSchematic,
  type SchematicRow,
} from "@/lib/schematics";
import { loadChunk, logError } from "@/lib/ui-log";

const WIDTH = 640;
const HEIGHT = 360;

const drawn = new Map<string, string | null>();
const drawing = new Map<string, Promise<string | null>>();
const onScreen = new Set<string>();

export interface SchematicThumbnails {
  drawn: ReadonlyMap<string, string | null>;
  broken: ReadonlySet<string>;
  markBroken: (key: string) => void;
}

export function thumbnailKey(
  instance: string,
  schematic: SchematicRow,
): string {
  return `${instance}/${schematic.file}/${schematic.modifiedAt}/${schematic.bytes}`;
}

export function thumbnailSeen(key: string, seen: boolean): void {
  if (seen) onScreen.add(key);
  else onScreen.delete(key);
}

async function draw(
  instance: string,
  schematic: SchematicRow,
): Promise<string | null> {
  try {
    const [{ renderThumbnail }, view] = await Promise.all([
      loadChunk(() => import("@/lib/schematic/scene")),
      viewSchematic(instance, schematic.file),
    ]);
    const url = await renderThumbnail(view, WIDTH, HEIGHT);
    void keepSchematicThumbnail(instance, schematic, url).catch(() => {});
    return url;
  } catch (error) {
    logError("warn", "schematic", error, `\nThumbnail of ${schematic.file}`);
    return null;
  }
}

function drawOnce(
  key: string,
  instance: string,
  schematic: SchematicRow,
): Promise<string | null> {
  const pending = drawing.get(key);
  if (pending) return pending;
  const started = draw(instance, schematic).finally(() => drawing.delete(key));
  drawing.set(key, started);
  return started;
}

function nextToDraw(waiting: SchematicRow[], instance: string): number {
  const seen = waiting.findIndex((row) =>
    onScreen.has(thumbnailKey(instance, row)),
  );
  return seen === -1 ? 0 : seen;
}

export function useSchematicThumbnails(
  instance: string,
  rows: SchematicRow[] | null,
): SchematicThumbnails {
  const [, setDrawnCount] = useState(drawn.size);
  const [broken, setBroken] = useState<ReadonlySet<string>>(() => new Set());

  const markBroken = useCallback((key: string) => {
    setBroken((known) => (known.has(key) ? known : new Set(known).add(key)));
  }, []);

  useEffect(() => {
    if (rows === null) return;
    let stopped = false;
    const waiting = rows.filter((row) => {
      const key = thumbnailKey(instance, row);
      return (
        !row.damaged &&
        (row.thumbnailUrl === null || broken.has(key)) &&
        !drawn.has(key)
      );
    });
    void (async () => {
      while (waiting.length > 0) {
        const [row] = waiting.splice(nextToDraw(waiting, instance), 1);
        const key = thumbnailKey(instance, row);
        if (drawn.has(key)) continue;
        const url = await drawOnce(key, instance, row);
        drawn.set(key, url);
        if (stopped) return;
        setDrawnCount(drawn.size);
      }
    })();
    return () => {
      stopped = true;
    };
  }, [instance, rows, broken]);

  return { drawn, broken, markBroken };
}
