const BYTES_PER_KB = 1000;
const BYTES_PER_MB = 1_000_000;
const BYTES_PER_GB = 1_000_000_000;
const ROUNDS_UP_TO_NEXT_UNIT = 0.9995;
const WHOLE_FROM = 9.95;
const MS_PER_DAY = 86_400_000;
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };

function amount(value: number): string {
  return value < WHOLE_FROM ? value.toFixed(1) : String(Math.round(value));
}

export function sizeLabel(bytes: number): string {
  if (bytes >= BYTES_PER_GB * ROUNDS_UP_TO_NEXT_UNIT) {
    return `${amount(bytes / BYTES_PER_GB)} GB`;
  }
  if (bytes >= BYTES_PER_MB * ROUNDS_UP_TO_NEXT_UNIT) {
    return `${amount(bytes / BYTES_PER_MB)} MB`;
  }
  return `${Math.max(1, Math.round(bytes / BYTES_PER_KB))} KB`;
}

export function plural(count: number, noun: string): string {
  if (count === 1) return noun;
  return /[^aeiou]y$/.test(noun) ? `${noun.slice(0, -1)}ies` : `${noun}s`;
}

export function counted(count: number, noun: string): string {
  return `${count} ${plural(count, noun)}`;
}

export function countedGrouped(count: number, noun: string): string {
  return `${count.toLocaleString("en-US")} ${plural(count, noun)}`;
}

export function textMatches(
  query: string,
  ...texts: (string | null | undefined)[]
): boolean {
  const wanted = query.trim().toLowerCase();
  if (wanted === "") return true;
  return texts.some((text) => text?.toLowerCase().includes(wanted));
}

export function dayOf(date: Date): number {
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();
}

function namedDay(at: Date, now: Date): string | null {
  const days = Math.round((dayOf(now) - dayOf(at)) / MS_PER_DAY);
  if (days === 0) return "Today";
  return days === 1 ? "Yesterday" : null;
}

function isSameYear(at: Date, now: Date): boolean {
  return at.getFullYear() === now.getFullYear();
}

function dateLabel(at: Date, now: Date): string {
  const format = isSameYear(at, now) ? DAY : DAY_AND_YEAR;
  return at.toLocaleDateString(undefined, format);
}

export function dayLabel(at: Date, now: Date): string {
  return namedDay(at, now) ?? dateLabel(at, now);
}

export function dayInSentence(at: Date, now: Date): string {
  return namedDay(at, now)?.toLowerCase() ?? dateLabel(at, now);
}

export function whenLabel(at: Date, now: Date): string {
  const day = namedDay(at, now);
  const time = at.toLocaleTimeString(undefined, TIME);
  if (day) return `${day}, ${time}`;
  const date = dateLabel(at, now);
  return isSameYear(at, now) ? `${date}, ${time}` : date;
}
