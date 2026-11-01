import { open } from "@tauri-apps/plugin-dialog";
import type { Schematic } from "./generated/Schematic";
import { invoke } from "@tauri-apps/api/core";
import type { SchematicRow } from "./generated/SchematicRow";
import type { SchematicView } from "./generated/SchematicView";
import type { SchematicViewRow } from "./generated/SchematicViewRow";
import { invokeFor } from "./instances";

export type { Schematic, SchematicRow, SchematicView, SchematicViewRow };

export interface Material {
  id: string;
  name: string;
  count: number;
  icon: string | null;
}

const SCHEMATIC_EXTENSION = "nbt";
const NUMBER = new Intl.NumberFormat("en-US");

export function listSchematics(instance: string): Promise<SchematicRow[]> {
  return invokeFor<SchematicRow[]>("schematics_list", instance);
}

export function schematicsShown(instance: string): Promise<boolean> {
  return invokeFor<boolean>("schematics_shown", instance);
}

export function viewSchematic(
  instance: string,
  file: string,
): Promise<SchematicViewRow> {
  return invokeFor<SchematicViewRow>("schematic_view", instance, { file });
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

export function materialsOf(view: SchematicView): Material[] {
  const counts = new Map<string, number>();
  for (let at = 3; at < view.blocks.length; at += 4) {
    const id = view.palette[view.blocks[at]]?.name;
    if (id) counts.set(id, (counts.get(id) ?? 0) + 1);
  }
  return [...counts]
    .map(([id, count]) => ({
      id,
      count,
      name: blockName(id, view.names),
      icon: view.icons[id] ?? null,
    }))
    .sort((one, other) =>
      one.count !== other.count
        ? other.count - one.count
        : one.name.localeCompare(other.name),
    );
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

export function layerLabel(layer: number, height: number): string {
  return layer >= height ? `All ${height}` : `1 to ${layer}`;
}
