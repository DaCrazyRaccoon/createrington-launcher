import { useCallback, useEffect, useRef, useState } from "react";
import {
  getSchematicBlockIcons,
  getSchematicBlocks,
  type SchematicBlock,
} from "@/lib/schematics";
import { showFailure } from "@/components/toasts/show";

export interface BlockCatalog {
  blocks: SchematicBlock[] | null;
  icons: Record<string, string | null>;
  askIcons: (ids: string[]) => void;
}

const ICONS_AT_ONCE = 200;
const catalogs = new Map<string, Promise<SchematicBlock[]>>();

function catalogOf(instance: string): Promise<SchematicBlock[]> {
  let found = catalogs.get(instance);
  if (!found) {
    found = getSchematicBlocks(instance);
    found.catch(() => catalogs.delete(instance));
    catalogs.set(instance, found);
  }
  return found;
}

export function useBlockCatalog(
  instance: string,
  wanted: boolean,
): BlockCatalog {
  const [loaded, setLoaded] = useState<{
    of: string;
    blocks: SchematicBlock[];
  } | null>(null);
  const [icons, setIcons] = useState<Record<string, string | null>>({});
  const asked = useRef(new Set<string>());

  useEffect(() => {
    if (!wanted) return;
    let stale = false;
    catalogOf(instance)
      .then((blocks) => {
        if (!stale) setLoaded({ of: instance, blocks });
      })
      .catch((error: unknown) => {
        if (!stale) showFailure(error);
      });
    return () => {
      stale = true;
    };
  }, [instance, wanted]);

  const askIcons = useCallback(
    (ids: string[]) => {
      const missing = ids.filter((id) => !asked.current.has(id));
      if (missing.length === 0) return;
      for (let start = 0; start < missing.length; start += ICONS_AT_ONCE) {
        const batch = missing.slice(start, start + ICONS_AT_ONCE);
        batch.forEach((id) => asked.current.add(id));
        getSchematicBlockIcons(instance, batch)
          .then((found) =>
            setIcons((now) => {
              const next = { ...now };
              for (const id of batch) next[id] = found[id] ?? null;
              return next;
            }),
          )
          .catch(() => batch.forEach((id) => asked.current.delete(id)));
      }
    },
    [instance],
  );

  return {
    blocks: loaded?.of === instance ? loaded.blocks : null,
    icons,
    askIcons,
  };
}
