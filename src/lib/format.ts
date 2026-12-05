import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";

const BYTES_PER_KB = 1000;
const BYTES_PER_MB = 1_000_000;
const BYTES_PER_GB = 1_000_000_000;
const ROUNDS_UP_TO_NEXT_UNIT = 0.9995;
const WHOLE_FROM = 9.95;
const MS_PER_DAY = 86_400_000;
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };
const GROUPED: Intl.NumberFormatOptions = {};
const WHOLE: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };
const ONE_DECIMAL: Intl.NumberFormatOptions = {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
};
const WHOLE_PERCENT: Intl.NumberFormatOptions = {
  style: "percent",
  maximumFractionDigits: 0,
  useGrouping: false,
};
const SOURCE_LANGUAGE = "en";

const numberFormats = new WeakMap<
  Intl.NumberFormatOptions,
  Map<string, Intl.NumberFormat>
>();

function numberFormatOf(options: Intl.NumberFormatOptions): Intl.NumberFormat {
  const language = i18n.locale;
  let byLanguage = numberFormats.get(options);
  if (!byLanguage) {
    byLanguage = new Map();
    numberFormats.set(options, byLanguage);
  }
  let format = byLanguage.get(language);
  if (!format) {
    format = new Intl.NumberFormat(language, options);
    byLanguage.set(language, format);
  }
  return format;
}

export function numberLabel(
  value: number,
  options: Intl.NumberFormatOptions = GROUPED,
): string {
  return numberFormatOf(options).format(value);
}

export function percentLabel(share: number): string {
  return numberLabel(share, WHOLE_PERCENT);
}

export function listLabel(names: string[]): string {
  return new Intl.ListFormat(i18n.locale, { type: "unit" }).format(names);
}

function dateLanguage(): string | undefined {
  return i18n.locale === SOURCE_LANGUAGE ? undefined : i18n.locale;
}

export function dateLabel(
  at: Date,
  options?: Intl.DateTimeFormatOptions,
): string {
  return at.toLocaleDateString(dateLanguage(), options);
}

export function timeLabel(
  at: Date,
  options?: Intl.DateTimeFormatOptions,
): string {
  return at.toLocaleTimeString(dateLanguage(), options);
}

function amount(value: number): string {
  return numberLabel(value, value < WHOLE_FROM ? ONE_DECIMAL : WHOLE);
}

export function sizeLabel(bytes: number): string {
  if (bytes >= BYTES_PER_GB * ROUNDS_UP_TO_NEXT_UNIT) {
    const gigabytes = amount(bytes / BYTES_PER_GB);
    return t`${gigabytes} GB`;
  }
  if (bytes >= BYTES_PER_MB * ROUNDS_UP_TO_NEXT_UNIT) {
    const megabytes = amount(bytes / BYTES_PER_MB);
    return t`${megabytes} MB`;
  }
  const kilobytes = numberLabel(
    Math.max(1, Math.round(bytes / BYTES_PER_KB)),
    WHOLE,
  );
  return t`${kilobytes} KB`;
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

function daysBefore(at: Date, now: Date): number {
  return Math.round((dayOf(now) - dayOf(at)) / MS_PER_DAY);
}

function namedDay(at: Date, now: Date): string | null {
  const days = daysBefore(at, now);
  if (days === 0) return t`Today`;
  return days === 1 ? t`Yesterday` : null;
}

function namedDayInSentence(at: Date, now: Date): string | null {
  const days = daysBefore(at, now);
  if (days === 0) return t`today`;
  return days === 1 ? t`yesterday` : null;
}

function isSameYear(at: Date, now: Date): boolean {
  return at.getFullYear() === now.getFullYear();
}

function shortDate(at: Date, now: Date): string {
  return dateLabel(at, isSameYear(at, now) ? DAY : DAY_AND_YEAR);
}

export function dayLabel(at: Date, now: Date): string {
  return namedDay(at, now) ?? shortDate(at, now);
}

export function dayInSentence(at: Date, now: Date): string {
  return namedDayInSentence(at, now) ?? shortDate(at, now);
}

export function whenLabel(at: Date, now: Date): string {
  const day = namedDay(at, now);
  const time = timeLabel(at, TIME);
  if (day) return t`${day}, ${time}`;
  const date = shortDate(at, now);
  return isSameYear(at, now) ? t`${date}, ${time}` : date;
}

export function whenInSentence(at: Date, now: Date): string {
  const day = namedDayInSentence(at, now);
  if (!day) return whenLabel(at, now);
  const time = timeLabel(at, TIME);
  return t`${day}, ${time}`;
}
