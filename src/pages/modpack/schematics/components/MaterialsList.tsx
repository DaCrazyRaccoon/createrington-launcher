import {
  Fragment,
  useEffect,
  useMemo,
  useRef,
  type CSSProperties,
  type ReactNode,
} from "react";
import {
  cn,
  Popover,
  PopoverAnchor,
  PopoverContent,
  Skeleton,
} from "@createrington/ui";
import { ArrowLeftRight, Box, Undo2 } from "lucide-react";
import {
  countLabel,
  listNames,
  materialsOf,
  missingLine,
  placedBlocksOf,
  type Material,
  type PlacedBlock,
  type SchematicViewRow,
} from "@/lib/schematics";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { Row } from "@/components/ui/row";

interface MaterialsListProps {
  view: SchematicViewRow | null;
  cleared: Material | null;
  highlighted: string | null;
  swappedFrom: Record<string, string[]>;
  picking: string | null;
  picker: (block: PlacedBlock) => ReactNode;
  onHighlight: (id: string | null) => void;
  onSwap: (id: string) => void;
  onUndo: (id: string) => void;
  onClosePicker: () => void;
}

const ROW = "h-8 w-full gap-2.5 pr-9 pl-2";
const ROW_ACTION =
  "absolute top-1 right-1 size-6 opacity-0 transition-[opacity,color,background-color] group-hover:opacity-100 focus-visible:opacity-100 [&_svg]:size-3.5";

const ICON_PX = 20;
const LOADING_ROWS = 8;

function atlasStyle(atlas: string): CSSProperties {
  return { "--atlas": `url("${atlas}")` } as CSSProperties;
}

function swappable(material: Material): string | null {
  return material.blocks.length === 1 ? material.blocks[0] : null;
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

export function MaterialsList({
  view,
  cleared,
  highlighted,
  swappedFrom,
  picking,
  picker,
  onHighlight,
  onSwap,
  onUndo,
  onClosePicker,
}: MaterialsListProps) {
  const list = useRef<HTMLUListElement>(null);
  const materials = useMemo(
    () => (view ? [...materialsOf(view), ...(cleared ? [cleared] : [])] : null),
    [view, cleared],
  );
  const atlas = view?.atlasUrl ?? null;
  const missing = view ? missingLine(view.missing, view.names) : null;
  const picked = useMemo(
    () =>
      (view && picking !== null
        ? placedBlocksOf(view).find((block) => block.id === picking)
        : null) ?? null,
    [view, picking],
  );

  useEffect(() => {
    if (highlighted === null) return;
    list.current
      ?.querySelector("[aria-pressed='true']")
      ?.scrollIntoView({ block: "nearest" });
  }, [highlighted]);

  return (
    <aside
      aria-label="Materials"
      className="bg-card ring-edge flex min-h-0 w-66 shrink-0 flex-col overflow-hidden rounded-md ring-1"
    >
      <div className="border-border flex h-10 shrink-0 items-center gap-1.5 border-b px-3.5">
        <span className="text-sm font-semibold">Materials</span>
        {materials && (
          <span className="text-muted-foreground text-sm tabular-nums">
            ({materials.length})
          </span>
        )}
      </div>
      <Popover
        open={picked !== null}
        onOpenChange={(open) => {
          if (!open) onClosePicker();
        }}
      >
        <ul
          ref={list}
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
                const pressed = material.id === highlighted;
                const block = swappable(material);
                const swapped = material.blocks.find(
                  (id) => swappedFrom[id] !== undefined,
                );
                const was = swapped ? swappedFrom[swapped] : null;
                const open = picked !== null && block === picked.id;
                const row = (
                  <li
                    className={cn(
                      "group relative rounded-md",
                      open && "bg-selected",
                    )}
                  >
                    <Row
                      aria-pressed={pressed}
                      selected={pressed}
                      className={ROW}
                      onClick={() => onHighlight(pressed ? null : material.id)}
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
                      {was && (
                        <ArrowLeftRight
                          role="img"
                          aria-label={`Swapped from ${listNames(was)}`}
                          className="text-primary size-3.5 shrink-0"
                        />
                      )}
                      <span className="text-muted-foreground text-xs tabular-nums">
                        {countLabel(material.count)}
                      </span>
                    </Row>
                    {swapped && was ? (
                      <Hint
                        text={`Undo the swap of ${listNames(was)}`}
                        side="left"
                      >
                        <IconButton
                          label={`Undo the swap of ${listNames(was)}`}
                          className={ROW_ACTION}
                          onClick={() => onUndo(swapped)}
                        >
                          <Undo2 />
                        </IconButton>
                      </Hint>
                    ) : block ? (
                      <Hint text="Swap" side="left">
                        <IconButton
                          label={`Swap ${material.name}`}
                          className={cn(ROW_ACTION, open && "opacity-100")}
                          onClick={() => onSwap(block)}
                        >
                          <ArrowLeftRight />
                        </IconButton>
                      </Hint>
                    ) : null}
                  </li>
                );
                return open ? (
                  <PopoverAnchor key={material.id} asChild>
                    {row}
                  </PopoverAnchor>
                ) : (
                  <Fragment key={material.id}>{row}</Fragment>
                );
              })}
        </ul>
        <PopoverContent
          side="left"
          align="start"
          sideOffset={14}
          collisionPadding={8}
          aria-label={picked ? `Swap ${picked.name}` : undefined}
          className="bg-card w-75 p-0 text-sm"
        >
          {picked && picker(picked)}
        </PopoverContent>
      </Popover>
      {missing && (
        <p className="border-border text-muted-foreground shrink-0 border-t px-3.5 pt-2.5 pb-3 text-xs">
          {missing}
        </p>
      )}
    </aside>
  );
}
