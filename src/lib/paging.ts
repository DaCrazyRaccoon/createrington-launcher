export type PageItem = number | "gap";

const MAX_PAGES_WITHOUT_GAP = 5;

export function loadingRowCount(
  page: number,
  limit: number,
  total: number,
): number {
  return total > 0 ? Math.min(limit, Math.max(total - page * limit, 1)) : limit;
}

export function pageItems(page: number, totalPages: number): PageItem[] {
  if (totalPages <= MAX_PAGES_WITHOUT_GAP) {
    return Array.from({ length: totalPages }, (_, index) => index);
  }
  const last = totalPages - 1;
  if (page <= 2) return [0, 1, 2, 3, "gap", last];
  if (page >= totalPages - 3) {
    return [0, "gap", last - 3, last - 2, last - 1, last];
  }
  return [0, "gap", page - 1, page, page + 1, "gap", last];
}

export function plural(count: number, noun: string): string {
  if (count === 1) return noun;
  return /[^aeiou]y$/.test(noun) ? `${noun.slice(0, -1)}ies` : `${noun}s`;
}
