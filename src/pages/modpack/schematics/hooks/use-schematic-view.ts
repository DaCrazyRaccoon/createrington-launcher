import { useEffect, useState } from "react";
import { isFailure } from "@/lib/failure";
import { objectUrlOf } from "@/lib/images";
import { viewSchematic, type SchematicView } from "@/lib/schematics";

export interface SchematicViewState {
  view: SchematicView | null;
  atlas: string | null;
  failure: string | null;
}

const UNKNOWN_FAILURE = "The schematic could not be shown.";
const NOTHING: SchematicViewState = { view: null, atlas: null, failure: null };

interface Loaded extends SchematicViewState {
  of: string;
}

export function useSchematicView(
  instance: string,
  file: string,
): SchematicViewState {
  const key = `${instance}/${file}`;
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  useEffect(() => {
    let stale = false;
    let atlas: string | null = null;
    viewSchematic(instance, file)
      .then((view) => {
        if (stale) return;
        atlas = objectUrlOf(view.atlas);
        setLoaded({ of: key, view, atlas, failure: null });
      })
      .catch((error: unknown) => {
        if (stale) return;
        const failure = isFailure(error) ? error.message : UNKNOWN_FAILURE;
        setLoaded({ of: key, view: null, atlas: null, failure });
      });
    return () => {
      stale = true;
      if (atlas) URL.revokeObjectURL(atlas);
    };
  }, [instance, file, key]);

  if (loaded === null || loaded.of !== key) return NOTHING;
  return { view: loaded.view, atlas: loaded.atlas, failure: loaded.failure };
}
