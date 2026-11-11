import { open } from "@tauri-apps/plugin-dialog";
import type { Schematic } from "./generated/Schematic";
import { invoke } from "@tauri-apps/api/core";
import type { ItemCount } from "./generated/ItemCount";
import type { SchematicBlock } from "./generated/SchematicBlock";
import type { SchematicRow } from "./generated/SchematicRow";
import type { SchematicView } from "./generated/SchematicView";
import type { SchematicViewRow } from "./generated/SchematicViewRow";
import type { SubLevel } from "./generated/SubLevel";
import { invokeFor } from "./instances";

export type {
  Schematic,
  SchematicBlock,
  SchematicRow,
  SchematicView,
  SchematicViewRow,
  SubLevel,
};

export interface Material {
  id: string;
  name: string;
  count: number;
  icon: string | null;
  blocks: string[];
}

export interface PlacedBlock {
  id: string;
  name: string;
  count: number;
}

export type Swaps = Record<string, string>;

export const AIR = "minecraft:air";

const SCHEMATIC_EXTENSION = "nbt";
const NUMBER = new Intl.NumberFormat("en-US");
const NOT_IN_A_FILE_NAME = /[/\\:*?"<>|]/;
const DEVICE_NAME = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])\s*(\.|$)/i;

export function listSchematics(instance: string): Promise<SchematicRow[]> {
  return invokeFor<SchematicRow[]>("schematics_list", instance);
}

export function schematicsShown(instance: string): Promise<boolean> {
  return invokeFor<boolean>("schematics_shown", instance);
}

export function viewSchematic(
  instance: string,
  file: string,
  swaps: Swaps = {},
): Promise<SchematicViewRow> {
  return invokeFor<SchematicViewRow>("schematic_view", instance, {
    file,
    swaps,
  });
}

export function schematicBlocks(instance: string): Promise<SchematicBlock[]> {
  return invokeFor<SchematicBlock[]>("schematic_blocks", instance);
}

export function schematicBlockIcons(
  instance: string,
  blocks: string[],
): Promise<Record<string, string>> {
  return invokeFor<Record<string, string>>("schematic_block_icons", instance, {
    blocks,
  });
}

export function saveSchematic(
  instance: string,
  file: string,
  swaps: Swaps,
  name: string | null,
): Promise<string> {
  return invokeFor<string>("schematic_save", instance, { file, swaps, name });
}

function pathOf(id: string): string {
  return id.slice(id.indexOf(":") + 1);
}

function namespaceOf(id: string): string {
  const at = id.indexOf(":");
  return at < 0 ? "minecraft" : id.slice(0, at);
}

function wordsOf(id: string): string[] {
  return pathOf(id).split("_");
}

export function blockKind(id: string): string {
  const words = wordsOf(id);
  return words[words.length - 1];
}

export function sameKind(
  blocks: SchematicBlock[],
  from: string,
): SchematicBlock[] {
  const kind = blockKind(from);
  if (wordsOf(from).length < 2) return [];
  const rank = (id: string) => [
    namespaceOf(id) === namespaceOf(from) ? 0 : 1,
    wordsOf(id).length,
  ];
  return blocks
    .filter(
      (block) =>
        block.id !== from &&
        wordsOf(block.id).length > 1 &&
        blockKind(block.id) === kind,
    )
    .map((block) => ({ block, rank: rank(block.id) }))
    .sort(
      (one, other) =>
        one.rank[0] - other.rank[0] ||
        one.rank[1] - other.rank[1] ||
        one.block.id.localeCompare(other.block.id),
    )
    .map(({ block }) => block);
}

function cores(from: string, to: string): [string[], string[]] {
  const one = wordsOf(from);
  const other = wordsOf(to);
  let start = 0;
  while (
    start < one.length &&
    start < other.length &&
    one[start] === other[start]
  ) {
    start++;
  }
  let end = 0;
  while (
    end < one.length - start - 1 &&
    end < other.length - start - 1 &&
    one[one.length - 1 - end] === other[other.length - 1 - end]
  ) {
    end++;
  }
  return [
    one.slice(start, one.length - end),
    other.slice(start, other.length - end),
  ];
}

function isSameKind(from: string, to: string): boolean {
  return (
    wordsOf(from).length > 1 &&
    wordsOf(to).length > 1 &&
    blockKind(from) === blockKind(to)
  );
}

function familyCore(id: string): string[] {
  return wordsOf(id).slice(0, -1);
}

function coreIndex(words: string[], core: string[]): number {
  return words.findIndex((_, start) =>
    core.every((word, offset) => words[start + offset] === word),
  );
}

export function familyWord(from: string): string {
  return familyCore(from).join(" ");
}

export function familyMembers(from: string, used: string[]): string[] {
  const core = familyCore(from);
  if (core.length === 0) return [];
  return used.filter(
    (id) =>
      id !== from &&
      namespaceOf(id) === namespaceOf(from) &&
      coreIndex(wordsOf(id), core) >= 0,
  );
}

export function familyOf(
  from: string,
  to: string,
  used: string[],
  known: Set<string>,
): Swaps {
  const found: Swaps = {};
  if (!isSameKind(from, to)) return found;
  const core = familyCore(from);
  const into = familyCore(to);
  for (const id of familyMembers(from, used)) {
    const words = wordsOf(id);
    const at = coreIndex(words, core);
    const swapped = [
      ...words.slice(0, at),
      ...into,
      ...words.slice(at + core.length),
    ].join("_");
    const twin = `${namespaceOf(to)}:${swapped}`;
    if (twin !== id && known.has(twin)) found[id] = twin;
  }
  return found;
}

export function suggestedName(name: string, swaps: Swaps): string {
  const words = new Set(
    Object.entries(swaps).map(([from, to]) =>
      isSameKind(from, to) ? cores(from, to)[1].join(" ") : "",
    ),
  );
  const [only] = words;
  return words.size === 1 && only ? `${name} (${only})` : `${name} (modified)`;
}

export function listNames(names: string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

export function modifiedLabel(swaps: Swaps): string {
  const count = Object.keys(swaps).length;
  return count === 1 ? "1 block modified" : `${count} blocks modified`;
}

export function fileNameProblem(stem: string): string | null {
  const name = stem.trim();
  if (name === "") return "Give the schematic a name.";
  if (
    NOT_IN_A_FILE_NAME.test(name) ||
    name.startsWith(".") ||
    name.endsWith(".")
  )
    return 'Leave out / \\ : * ? " < > | and dots at the ends.';
  if (DEVICE_NAME.test(name)) return "Windows reserves this name.";
  return null;
}

export function atlasBytes(key: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("schematic_atlas", { key });
}

export function meshBytes(key: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("schematic_mesh_data", { key });
}

export function keepSchematicThumbnail(
  instance: string,
  schematic: SchematicRow,
  dataUrl: string,
): Promise<void> {
  const image = dataUrl.slice(dataUrl.indexOf(",") + 1);
  return invokeFor<void>("schematic_thumbnail_keep", instance, {
    file: schematic.file,
    bytes: schematic.bytes,
    modifiedAt: schematic.modifiedAt,
    image,
  });
}

export function importSchematics(
  instance: string,
  paths: string[],
): Promise<string[]> {
  return invokeFor<string[]>("schematics_import", instance, { paths });
}

export function deleteSchematic(instance: string, file: string): Promise<void> {
  return invokeFor<void>("schematic_delete", instance, { file });
}

export function revealSchematic(instance: string, file: string): Promise<void> {
  return invokeFor<void>("schematic_reveal", instance, { file });
}

export function openSchematicsFolder(instance: string): Promise<void> {
  return invokeFor<void>("schematics_folder_open", instance);
}

export function chooseSchematicFiles(): Promise<string[] | null> {
  return open({
    multiple: true,
    directory: false,
    filters: [{ name: "Schematic", extensions: [SCHEMATIC_EXTENSION] }],
  });
}

export function blockName(id: string, names: Record<string, string>): string {
  const named = names[id];
  if (named) return named;
  const path = id.slice(id.indexOf(":") + 1);
  const last = path.slice(path.lastIndexOf("/") + 1);
  return last
    .split("_")
    .filter((word) => word !== "")
    .map((word) => word[0].toUpperCase() + word.slice(1))
    .join(" ");
}

export function rowOf(block: {
  name: string;
  listedAs: string | null;
}): string {
  return block.listedAs ?? block.name;
}

function mostFirst(one: Material, other: Material): number {
  return one.count !== other.count
    ? other.count - one.count
    : one.name.localeCompare(other.name);
}

function statesOf(stretches: number[][]): Set<number> {
  const states = new Set<number>();
  for (const blocks of stretches) {
    for (let at = 3; at < blocks.length; at += 4) states.add(blocks[at]);
  }
  return states;
}

function* placedStatesOf(view: SchematicView): Generator<number> {
  for (const blocks of [view.blocks, ...movingBlocksOf(view)]) {
    for (let at = 3; at < blocks.length; at += 4) yield blocks[at];
  }
}

function movingBlocksOf(view: SchematicView): number[][] {
  return view.subLevels.map((part) => part.blocks);
}

function rowsOf(
  view: SchematicView,
  items: ItemCount[],
  states: Set<number>,
): Material[] {
  const blocks = new Map<string, string[]>();
  for (const state of states) {
    const block = view.palette[state];
    if (!block || block.listedAs === null) continue;
    const listed = blocks.get(block.listedAs);
    if (!listed) blocks.set(block.listedAs, [block.name]);
    else if (!listed.includes(block.name)) listed.push(block.name);
  }
  return items
    .map(({ id, count }) => ({
      id,
      count,
      name: blockName(id, view.names),
      icon: view.icons[id] ?? null,
      blocks: blocks.get(id) ?? [],
    }))
    .sort(mostFirst);
}

export function materialsOf(view: SchematicView): Material[] {
  return rowsOf(view, view.items, statesOf([view.blocks]));
}

export function movingMaterialsOf(view: SchematicView): Material[] {
  return rowsOf(view, view.subLevelItems, statesOf(movingBlocksOf(view)));
}

export function unlistedBlocksOf(view: SchematicView): Material[] {
  const counts = new Map<string, number>();
  for (const state of placedStatesOf(view)) {
    const block = view.palette[state];
    if (!block || block.listedAs !== null) continue;
    counts.set(block.name, (counts.get(block.name) ?? 0) + 1);
  }
  return [...counts]
    .map(([id, count]) => ({
      id,
      count,
      name: blockName(id, view.names),
      icon: view.icons[id] ?? null,
      blocks: [id],
    }))
    .sort(mostFirst);
}

export function placedBlocksOf(view: SchematicView): PlacedBlock[] {
  const counts = new Map<string, number>();
  for (const state of placedStatesOf(view)) {
    const id = view.palette[state]?.name;
    if (id) counts.set(id, (counts.get(id) ?? 0) + 1);
  }
  return [...counts].map(([id, count]) => ({
    id,
    count,
    name: blockName(id, view.names),
  }));
}

export function countLabel(count: number): string {
  return NUMBER.format(count);
}

export function sizeLine(schematic: Schematic): string | null {
  if (schematic.size === null || schematic.blocks === null) return null;
  const blocks =
    schematic.blocks === 1
      ? "1 block"
      : `${countLabel(schematic.blocks)} blocks`;
  return `${schematic.size.join(" x ")} · ${blocks}`;
}

export function missingLine(
  missing: string[],
  names: Record<string, string>,
): string | null {
  if (missing.length === 0) return null;
  const listed = missing.map((id) => blockName(id, names)).join(", ");
  return missing.length === 1
    ? `1 block is drawn by its mod in the game and is not shown here: ${listed}`
    : `${missing.length} blocks are drawn by their mods in the game and are not shown here: ${listed}`;
}
