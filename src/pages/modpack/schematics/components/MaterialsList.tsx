import {
  Fragment,
  useEffect,
  useMemo,
  useRef,
  useState,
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
  movingMaterialsOf,
  placedBlocksOf,
  unlistedBlocksOf,
  type Material,
  type PlacedBlock,
  type SchematicViewRow,
} from "@/lib/schematics";
import { Caption } from "@/components/ui/caption";
import { CloseButton } from "@/components/ui/close-button";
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

interface Listed {
  key: string;
  material: Material;
}

interface Asked {
  key: string;
  chosen: boolean;
}

const ROW = "h-8 w-full gap-2.5 pr-9 pl-2";
const CHOICE = "h-8 w-full gap-2.5 px-2";
const ROW_ACTION =
  "absolute top-1 right-1 size-6 opacity-0 transition-[opacity,color,background-color] group-hover:opacity-100 focus-visible:opacity-100 [&_svg]:size-3.5";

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

function BlockIcon({
  view,
  icon,
}: {
  view: SchematicViewRow | null;
  icon: string | null | undefined;
}) {
  const uv = icon ? view?.textures[icon] : null;
  return uv ? (
    <span className="size-5 shrink-0 rounded-xs" style={iconStyle(uv)} />
  ) : (
    <span className="bg-secondary text-muted-foreground grid size-5 shrink-0 place-items-center rounded-xs">
      <Box className="size-3" />
    </span>
  );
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
  const list = useRef<HTMLDivElement>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  const materials = useMemo<Listed[] | null>(
    () =>
      view
        ? [...materialsOf(view), ...(cleared ? [cleared] : [])].map(
            (material) => ({ key: `item:${material.id}`, material }),
          )
        : null,
    [view, cleared],
  );
  const unlisted = useMemo<Listed[]>(
    () =>
      view
        ? unlistedBlocksOf(view).map((material) => ({
            key: `block:${material.id}`,
            material,
          }))
        : [],
    [view],
  );
  const moving = useMemo<Listed[]>(
    () =>
      view
        ? movingMaterialsOf(view).map((material) => ({
            key: `moving:${material.id}`,
            material,
          }))
        : [],
    [view],
  );
  const placed = useMemo(() => (view ? placedBlocksOf(view) : []), [view]);
  const atlas = view?.atlasUrl ?? null;
  const missing = view ? missingLine(view.missing, view.names) : null;
  const picked =
    (picking !== null ? placed.find((block) => block.id === picking) : null) ??
    null;
  const choosing =
    (asked && !asked.chosen
      ? [...(materials ?? []), ...moving, ...unlisted].find(
          (listed) => listed.key === asked.key,
        )?.material
      : null) ?? null;
  const popover = picked !== null || choosing !== null;

  useEffect(() => {
    if (highlighted === null) return;
    list.current
      ?.querySelector("[aria-pressed='true']")
      ?.scrollIntoView({ block: "nearest" });
  }, [highlighted]);

  function close() {
    setAsked(null);
    onClosePicker();
  }

  function row({ key, material }: Listed) {
    const pressed = material.id === highlighted;
    const swapped = material.blocks.find((id) => swappedFrom[id] !== undefined);
    const was = swapped ? swappedFrom[swapped] : null;
    const open = popover && asked?.key === key;
    const item = (
      <li className={cn("group relative rounded-md", open && "bg-selected")}>
        <Row
          aria-pressed={pressed}
          selected={pressed}
          className={ROW}
          onClick={() => onHighlight(pressed ? null : material.id)}
        >
          <BlockIcon view={view} icon={material.icon} />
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
          <Hint text={`Undo the swap of ${listNames(was)}`} side="left">
            <IconButton
              label={`Undo the swap of ${listNames(was)}`}
              className={ROW_ACTION}
              onClick={() => onUndo(swapped)}
            >
              <Undo2 />
            </IconButton>
          </Hint>
        ) : material.blocks.length > 0 ? (
          <Hint text="Swap" side="left">
            <IconButton
              label={`Swap ${material.name}`}
              className={cn(ROW_ACTION, open && "opacity-100")}
              onClick={() => {
                const only = material.blocks.length === 1;
                setAsked({ key, chosen: only });
                if (only) onSwap(material.blocks[0]);
              }}
            >
              <ArrowLeftRight />
            </IconButton>
          </Hint>
        ) : null}
      </li>
    );
    return open ? (
      <PopoverAnchor key={key} asChild>
        {item}
      </PopoverAnchor>
    ) : (
      <Fragment key={key}>{item}</Fragment>
    );
  }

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
        open={popover}
        onOpenChange={(open) => {
          if (!open) close();
        }}
      >
        <div
          ref={list}
          className="min-h-0 flex-1 overflow-y-auto px-1.5 pt-1.5 pb-2"
          style={atlas ? atlasStyle(atlas) : undefined}
        >
          <ul>
            {materials === null
              ? Array.from({ length: LOADING_ROWS }, (_, index) => (
                  <li
                    key={index}
                    className="flex h-8 items-center gap-2.5 px-2"
                  >
                    <Skeleton className="size-5 rounded-xs" />
                    <Skeleton className="h-3 flex-1" />
                  </li>
                ))
              : materials.map(row)}
          </ul>
          {moving.length > 0 && (
            <>
              <Caption className="px-2 pt-4 pb-1.5">
                Moving parts, built by hand
              </Caption>
              <ul>{moving.map(row)}</ul>
            </>
          )}
          {unlisted.length > 0 && (
            <>
              <Caption className="px-2 pt-4 pb-1.5">
                Skipped by the schematicannon
              </Caption>
              <ul>{unlisted.map(row)}</ul>
            </>
          )}
        </div>
        <PopoverContent
          side="left"
          align="start"
          sideOffset={14}
          collisionPadding={8}
          aria-label={
            picked
              ? `Swap ${picked.name}`
              : choosing
                ? `Swap ${choosing.name}`
                : undefined
          }
          className="bg-card w-75 p-0 text-sm"
        >
          {picked
            ? picker(picked)
            : choosing && (
                <div className="flex flex-col pb-2">
                  <div className="flex h-11 shrink-0 items-center gap-2 pr-3 pl-3.5">
                    <div className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-[13px] leading-[17px] font-semibold">
                        Swap {choosing.name}
                      </span>
                      <span className="text-muted-foreground text-xs">
                        Choose the block to swap
                      </span>
                    </div>
                    <CloseButton label="Close" onClick={close} />
                  </div>
                  <ul className="px-1.5">
                    {choosing.blocks.map((id) => {
                      const block = placed.find((one) => one.id === id);
                      return (
                        block && (
                          <li key={id}>
                            <Row
                              className={CHOICE}
                              onClick={() => {
                                if (asked) setAsked({ ...asked, chosen: true });
                                onSwap(id);
                              }}
                            >
                              <BlockIcon view={view} icon={view?.icons[id]} />
                              <span className="min-w-0 flex-1 truncate text-[13px]">
                                {block.name}
                              </span>
                              <span className="text-muted-foreground text-xs tabular-nums">
                                {countLabel(block.count)}
                              </span>
                            </Row>
                          </li>
                        )
                      );
                    })}
                  </ul>
                </div>
              )}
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
