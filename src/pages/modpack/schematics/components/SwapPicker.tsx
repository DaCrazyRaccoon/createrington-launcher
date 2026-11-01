import { useEffect, useMemo, useState } from "react";
import { Checkbox, Label, Skeleton } from "@createrington/ui";
import {
  blockName,
  countLabel,
  familyMembers,
  familyOf,
  familyWord,
  listNames,
  sameKind,
  type Material,
  type SchematicBlock,
  type Swaps,
} from "@/lib/schematics";
import { CloseButton } from "@/components/ui/close-button";
import { SearchField } from "@/components/ui/search-field";
import type { BlockCatalog } from "@/pages/modpack/schematics/hooks/use-block-catalog";

interface SwapPickerProps {
  from: Material;
  materials: Material[];
  swappedTo: string[];
  catalog: BlockCatalog;
  onPick: (swaps: Swaps) => void;
  onClose: () => void;
}

interface Group {
  label: string;
  blocks: SchematicBlock[];
}

const MOST_FOUND = 60;
const LOADING_ROWS = 6;
const ROW =
  "flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left transition-colors hover:bg-white/8 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

function nameOf(block: SchematicBlock): string {
  return block.name ?? blockName(block.id, {});
}

function BlockIcon({ url }: { url: string | null | undefined }) {
  return url ? (
    <img
      src={url}
      alt=""
      draggable={false}
      className="size-5 shrink-0 rounded-xs object-cover object-top [image-rendering:pixelated]"
    />
  ) : (
    <span className="bg-secondary size-5 shrink-0 rounded-xs" />
  );
}

export function SwapPicker({
  from,
  materials,
  swappedTo,
  catalog,
  onPick,
  onClose,
}: SwapPickerProps) {
  const [query, setQuery] = useState("");
  const [family, setFamily] = useState(true);
  const { blocks, icons, askIcons } = catalog;
  const used = useMemo(
    () =>
      materials
        .map((material) => material.id)
        .filter((id) => !swappedTo.includes(id)),
    [materials, swappedTo],
  );
  const members = useMemo(
    () =>
      familyMembers(from.id, used)
        .map((id) => materials.find((material) => material.id === id))
        .filter((material) => material !== undefined),
    [from.id, used, materials],
  );
  const known = useMemo(
    () => new Set((blocks ?? []).map((block) => block.id)),
    [blocks],
  );
  const groups = useMemo<Group[]>(() => {
    if (!blocks) return [];
    const wanted = query.trim().toLowerCase();
    const matches = (block: SchematicBlock) =>
      !wanted ||
      nameOf(block).toLowerCase().includes(wanted) ||
      block.id.includes(wanted);
    const kin = sameKind(blocks, from.id).filter(matches);
    const kinIds = new Set(kin.map((block) => block.id));
    const closeness = (block: SchematicBlock) => {
      const name = nameOf(block).toLowerCase();
      return name === wanted ? 0 : name.startsWith(wanted) ? 1 : 2;
    };
    const others = wanted
      ? blocks
          .filter(
            (block) =>
              block.id !== from.id && !kinIds.has(block.id) && matches(block),
          )
          .map((block) => ({ block, near: closeness(block) }))
          .sort(
            (one, other) =>
              one.near - other.near ||
              nameOf(one.block).length - nameOf(other.block).length ||
              nameOf(one.block).localeCompare(nameOf(other.block)),
          )
          .slice(0, MOST_FOUND)
          .map(({ block }) => block)
      : [];
    return [
      { label: "Same kind", blocks: kin },
      { label: "Other blocks", blocks: others },
    ].filter((group) => group.blocks.length > 0);
  }, [blocks, query, from.id]);

  useEffect(() => {
    askIcons(groups.flatMap((group) => group.blocks.map((block) => block.id)));
  }, [groups, askIcons]);

  function pick(to: string) {
    const swaps: Swaps = { [from.id]: to };
    if (family) Object.assign(swaps, familyOf(from.id, to, used, known));
    onPick(swaps);
  }

  const footer = !query.trim()
    ? "Search to find any other block"
    : groups.length === 0
      ? "No block matches"
      : null;
  const word = familyWord(from.id);

  return (
    <div className="flex h-110 flex-col">
      <div className="flex h-11 shrink-0 items-center gap-2 pr-3 pl-3.5">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-[13px] leading-[17px] font-semibold">
            Swap {from.name}
          </span>
          <span className="text-muted-foreground text-xs tabular-nums">
            {from.count === 1 ? "1 block" : `${countLabel(from.count)} blocks`}
          </span>
        </div>
        <CloseButton label="Close" onClick={onClose} />
      </div>
      <SearchField
        value={query}
        label="Search blocks"
        className="mx-2.5 mb-2"
        autoFocus
        onChange={setQuery}
      />
      {members.length > 0 && (
        <div className="bg-background mx-2.5 mb-2 flex items-start gap-2.5 rounded-md px-2.5 py-2 ring-1 ring-white/8">
          <Checkbox
            id="swap-family"
            className="mt-0.5"
            checked={family}
            onCheckedChange={(checked) => setFamily(checked === true)}
          />
          <Label
            htmlFor="swap-family"
            className="flex flex-col items-start gap-0.5 font-normal"
          >
            <span className="text-[13px] leading-[17px]">
              Swap the whole {word} family
            </span>
            <span className="text-muted-foreground text-xs leading-4">
              {listNames(
                members.map(
                  (member) => `${member.name} (${countLabel(member.count)})`,
                ),
              )}{" "}
              too
            </span>
          </Label>
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-2">
        {blocks === null ? (
          Array.from({ length: LOADING_ROWS }, (_, index) => (
            <div key={index} className="flex h-8 items-center gap-2.5 px-2">
              <Skeleton className="size-5 rounded-xs" />
              <Skeleton className="h-3 flex-1" />
            </div>
          ))
        ) : (
          <>
            {groups.map((group) => (
              <div key={group.label}>
                <p className="text-muted-foreground px-2 pt-2 pb-1 text-xs font-medium">
                  {group.label}
                </p>
                <ul>
                  {group.blocks.map((block) => (
                    <li key={block.id}>
                      <button
                        type="button"
                        className={ROW}
                        onClick={() => pick(block.id)}
                      >
                        <BlockIcon url={icons[block.id]} />
                        <span className="min-w-0 flex-1 truncate text-[13px]">
                          {nameOf(block)}
                        </span>
                        <span className="text-muted-foreground max-w-28 truncate text-xs">
                          {block.modName}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
            {footer && (
              <p className="text-muted-foreground px-2 py-3 text-center text-xs">
                {footer}
              </p>
            )}
          </>
        )}
      </div>
    </div>
  );
}
