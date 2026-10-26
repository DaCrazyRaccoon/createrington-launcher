import type { PaletteBlock } from "./generated/PaletteBlock";
import type { Schematic } from "./generated/Schematic";
import type { SchematicView } from "./generated/SchematicView";
import type { SchematicsFailureKind } from "./generated/SchematicsFailureKind";
import { invokeFor } from "./instances";

export type { PaletteBlock, Schematic, SchematicsFailureKind, SchematicView };

export function listSchematics(instance: string): Promise<Schematic[]> {
  return invokeFor<Schematic[]>("schematics_list", instance);
}

export function schematicsShown(instance: string): Promise<boolean> {
  return invokeFor<boolean>("schematics_shown", instance);
}

export function viewSchematic(
  instance: string,
  file: string,
): Promise<SchematicView> {
  return invokeFor<SchematicView>("schematic_view", instance, { file });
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
