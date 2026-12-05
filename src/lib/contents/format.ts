import { dateLabel, numberLabel } from "../format";

export function formatDate(iso: string | null): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? null : dateLabel(date);
}

const COMPACT: Intl.NumberFormatOptions = {
  notation: "compact",
  maximumFractionDigits: 1,
};

export function formatCount(count: number): string {
  return numberLabel(count, COMPACT);
}
