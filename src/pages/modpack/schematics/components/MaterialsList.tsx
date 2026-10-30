import { useEffect, useMemo, type CSSProperties } from "react";
import { Skeleton } from "@createrington/ui";
import { Box } from "lucide-react";
import { objectUrlOf } from "@/lib/images";
import {
  countLabel,
  materialsOf,
  missingLine,
  type SchematicView,
} from "@/lib/schematics";

interface MaterialsListProps {
  view: SchematicView | null;
}

const ICON_PX = 20;
const LOADING_ROWS = 8;

function atlasStyle(atlas: string): CSSProperties {
  return { "--atlas": `url("${atlas}")` } as CSSProperties;
}

function iconStyle(uv: [number, number, number, number]): CSSProperties {
  const [left, top, right] = uv;
  const scale = ICON_PX / (right - left);
  return {
    backgroundImage: "var(--atlas)",
    backgroundSize: `${scale}px ${scale}px`,
    backgroundPosition: `${-left * scale}px ${-top * scale}px`,
    imageRendering: "pixelated",
  };
}

export function MaterialsList({ view }: MaterialsListProps) {
  const materials = useMemo(() => (view ? materialsOf(view) : null), [view]);
  const atlas = useMemo(() => (view ? objectUrlOf(view.atlas) : null), [view]);
  const missing = view ? missingLine(view.missing, view.names) : null;

  useEffect(
    () => () => {
      if (atlas) URL.revokeObjectURL(atlas);
    },
    [atlas],
  );

  return (
    <aside
      aria-label="Materials"
      className="bg-card flex min-h-0 w-66 shrink-0 flex-col overflow-hidden rounded-md ring-1 ring-white/8"
    >
      <div className="border-border flex h-10 shrink-0 items-center gap-1.5 border-b px-3.5">
        <span className="text-sm font-semibold">Materials</span>
        {materials && (
          <span className="text-muted-foreground text-sm tabular-nums">
            ({materials.length})
          </span>
        )}
      </div>
      <ul
        className="min-h-0 flex-1 overflow-y-auto px-1.5 pt-1.5 pb-2"
        style={atlas ? atlasStyle(atlas) : undefined}
      >
        {materials === null
          ? Array.from({ length: LOADING_ROWS }, (_, index) => (
              <li key={index} className="flex h-8 items-center gap-2.5 px-2">
                <Skeleton className="size-5 rounded-xs" />
                <Skeleton className="h-3 flex-1" />
              </li>
            ))
          : materials.map((material) => {
              const uv = material.icon ? view?.textures[material.icon] : null;
              return (
                <li
                  key={material.id}
                  className="flex h-8 items-center gap-2.5 rounded-md px-2 hover:bg-white/8"
                >
                  {uv && view ? (
                    <span
                      className="size-5 shrink-0 rounded-xs"
                      style={iconStyle(uv)}
                    />
                  ) : (
                    <span className="bg-secondary text-muted-foreground grid size-5 shrink-0 place-items-center rounded-xs">
                      <Box className="size-3" />
                    </span>
                  )}
                  <span className="min-w-0 flex-1 truncate text-[13px]">
                    {material.name}
                  </span>
                  <span className="text-muted-foreground text-xs tabular-nums">
                    {countLabel(material.count)}
                  </span>
                </li>
              );
            })}
      </ul>
      {missing && (
        <p className="border-border text-muted-foreground shrink-0 border-t px-3.5 pt-2.5 pb-3 text-xs">
          {missing}
        </p>
      )}
    </aside>
  );
}
