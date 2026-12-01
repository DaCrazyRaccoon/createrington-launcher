import { plural, t } from "@lingui/core/macro";
import { open } from "@tauri-apps/plugin-dialog";
import type { ContentInstalled } from "./generated/ContentInstalled";
import type { ImportFile } from "./generated/ImportFile";
import { invokeFor, invokeInTurn } from "./instances";

export type { ImportFile };

const CONTENT_FILE_EXTENSIONS = ["jar", "zip"];

export function chooseContentFiles(): Promise<string[] | null> {
  return open({
    multiple: true,
    directory: false,
    filters: [
      {
        name: t`Mods, resource packs and shaders`,
        extensions: CONTENT_FILE_EXTENSIONS,
      },
    ],
  });
}

export function planImport(
  instance: string,
  paths: string[],
): Promise<ImportFile[]> {
  return invokeFor<ImportFile[]>("content_import_plan", instance, { paths });
}

export function importFiles(
  instance: string,
  paths: string[],
): Promise<ContentInstalled> {
  return invokeInTurn<ContentInstalled>("content_import", instance, {
    paths,
  });
}

export function addsAny(files: readonly ImportFile[]): boolean {
  return files.some((file) => file.verdict === "add");
}

export function importSummary(files: readonly ImportFile[] | null): string {
  if (!files || files.length === 0) return "";
  const added = files.filter((file) => file.verdict === "add").length;
  return plural(files.length, {
    one: `${added} of # file will be imported`,
    other: `${added} of # files will be imported`,
  });
}

export function nameInFolder(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}
