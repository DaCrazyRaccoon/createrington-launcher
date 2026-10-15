const MS_PER_DAY = 86_400_000;
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };

export function dayOf(date: Date): number {
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();
}

export function whenLabel(at: Date, now: Date): string {
  const time = at.toLocaleTimeString(undefined, TIME);
  const days = Math.round((dayOf(now) - dayOf(at)) / MS_PER_DAY);
  if (days === 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  if (at.getFullYear() !== now.getFullYear()) {
    return at.toLocaleDateString(undefined, DAY_AND_YEAR);
  }
  return `${at.toLocaleDateString(undefined, DAY)}, ${time}`;
}
