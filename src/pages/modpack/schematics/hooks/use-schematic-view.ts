import { useEffect, useState } from "react";
import { isFailure } from "@/lib/failure";
import {
  viewSchematic,
  type SchematicViewRow,
  type Swaps,
} from "@/lib/schematics";

export interface SchematicViewState {
  view: SchematicViewRow | null;
  failure: string | null;
  swapping: boolean;
}

const UNKNOWN_FAILURE = "The schematic could not be shown.";
const NOTHING: SchematicViewState = {
  view: null,
  failure: null,
  swapping: false,
};

interface Loaded {
  of: string;
  swapped: string;
  view: SchematicViewRow | null;
  failure: string | null;
}

function swapsKey(swaps: Swaps): string {
  return JSON.stringify(
    Object.entries(swaps).sort(([one], [other]) => one.localeCompare(other)),
  );
}

export function useSchematicView(
  instance: string,
  file: string,
  swaps: Swaps,
): SchematicViewState {
  const key = `${instance}/${file}`;
  const swapped = swapsKey(swaps);
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  useEffect(() => {
    let stale = false;
    const asked: Swaps = Object.fromEntries(JSON.parse(swapped) as string[][]);
    viewSchematic(instance, file, asked)
      .then((view) => {
        if (!stale) setLoaded({ of: key, swapped, view, failure: null });
      })
      .catch((error: unknown) => {
        if (stale) return;
        const failure = isFailure(error) ? error.message : UNKNOWN_FAILURE;
        setLoaded({ of: key, swapped, view: null, failure });
      });
    return () => {
      stale = true;
    };
  }, [instance, file, key, swapped]);

  if (loaded === null || loaded.of !== key) return NOTHING;
  return {
    view: loaded.view,
    failure: loaded.failure,
    swapping: loaded.swapped !== swapped,
  };
}
