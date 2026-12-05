import type { MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type { Page } from "./generated/Page";

export const SECTION_LABELS = {
  overview: msg`Overview`,
  versions: msg`Versions`,
  contents: msg({
    message: "Content",
    comment: "Section of an instance: its mods, resource packs and shaders",
  }),
  saves: msg({
    message: "Saves",
    comment: "Section of an instance: its saved worlds and their backups",
  }),
  screenshots: msg`Screenshots`,
  schematics: msg`Schematics`,
  options: msg`Options`,
} satisfies Partial<Record<Page, MessageDescriptor>>;

export type ModpackSection = keyof typeof SECTION_LABELS;

export const SECTIONS = Object.keys(SECTION_LABELS) as ModpackSection[];

export function isSection(page: Page): page is ModpackSection {
  return page in SECTION_LABELS;
}
