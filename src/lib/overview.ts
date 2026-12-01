import { plural, t } from "@lingui/core/macro";

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const TENTHS_PER_HOUR = 10;

export interface Played {
  unit: "minutes" | "hours";
  amount: number;
}

export function playedOf(seconds: number): Played | null {
  if (seconds < SECONDS_PER_MINUTE) return null;
  if (seconds < SECONDS_PER_HOUR) {
    return {
      unit: "minutes",
      amount: Math.floor(seconds / SECONDS_PER_MINUTE),
    };
  }
  return {
    unit: "hours",
    amount:
      Math.round((seconds / SECONDS_PER_HOUR) * TENTHS_PER_HOUR) /
      TENTHS_PER_HOUR,
  };
}

export function playedLabel(seconds: number): string {
  const played = playedOf(seconds);
  if (!played) return t`Under a minute`;
  const amount = played.amount;
  return played.unit === "minutes"
    ? plural(amount, { one: "# minute", other: "# minutes" })
    : plural(amount, { one: "# hour", other: "# hours" });
}
