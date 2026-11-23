import type { Page } from "./generated/Page";

export const SECTION_LABELS = {
  overview: "Overview",
  versions: "Versions",
  contents: "Contents",
  saves: "Saves",
  screenshots: "Screenshots",
  schematics: "Schematics",
  options: "Options",
} as const satisfies Partial<Record<Page, string>>;

export type ModpackSection = keyof typeof SECTION_LABELS;

export const SECTIONS = Object.keys(SECTION_LABELS) as ModpackSection[];

export function isSection(page: Page): page is ModpackSection {
  return page in SECTION_LABELS;
}
