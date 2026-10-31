import { useEffect, useState } from "react";
import { isFailure } from "@/lib/failure";
import { viewSchematic, type SchematicViewRow } from "@/lib/schematics";

export interface SchematicViewState {
  view: SchematicViewRow | null;
  failure: string | null;
}

const UNKNOWN_FAILURE = "The schematic could not be shown.";
const NOTHING: SchematicViewState = { view: null, failure: null };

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
    viewSchematic(instance, file)
      .then((view) => {
        if (!stale) setLoaded({ of: key, view, failure: null });
      })
      .catch((error: unknown) => {
        if (stale) return;
        const failure = isFailure(error) ? error.message : UNKNOWN_FAILURE;
        setLoaded({ of: key, view: null, failure });
      });
    return () => {
      stale = true;
    };
  }, [instance, file, key]);

  if (loaded === null || loaded.of !== key) return NOTHING;
  return { view: loaded.view, failure: loaded.failure };
}
