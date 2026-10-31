import { useEffect, useState } from "react";
import { viewSchematic, type Schematic } from "@/lib/schematics";

const WIDTH = 640;
const HEIGHT = 360;

const drawn = new Map<string, string | null>();
const drawing = new Map<string, Promise<string | null>>();

export function thumbnailKey(instance: string, schematic: Schematic): string {
  return `${instance}/${schematic.file}/${schematic.modifiedAt}/${schematic.bytes}`;
}

async function draw(
  instance: string,
  schematic: Schematic,
): Promise<string | null> {
  try {
    const [{ renderThumbnail }, view] = await Promise.all([
      import("@/lib/schematicScene"),
      viewSchematic(instance, schematic.file),
    ]);
    return await renderThumbnail(view, WIDTH, HEIGHT);
  } catch {
    return null;
  }
}

function drawOnce(
  key: string,
  instance: string,
  schematic: Schematic,
): Promise<string | null> {
  const pending = drawing.get(key);
  if (pending) return pending;
  const started = draw(instance, schematic).finally(() => drawing.delete(key));
  drawing.set(key, started);
  return started;
}

export function useSchematicThumbnails(
  instance: string,
  rows: Schematic[] | null,
): Map<string, string | null> {
  const [, setDrawnCount] = useState(drawn.size);

  useEffect(() => {
    if (rows === null) return;
    let stopped = false;
    const waiting = rows.filter(
      (row) => !row.damaged && !drawn.has(thumbnailKey(instance, row)),
    );
    void (async () => {
      for (const row of waiting) {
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
  }, [instance, rows]);

  return drawn;
}
