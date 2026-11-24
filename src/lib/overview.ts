import { counted } from "./format";

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const HOURS = new Intl.NumberFormat("en-US", {
  minimumFractionDigits: 0,
  maximumFractionDigits: 1,
});

export function playedLabel(seconds: number): string {
  if (seconds < SECONDS_PER_MINUTE) return "Under a minute";
  if (seconds < SECONDS_PER_HOUR) {
    return counted(Math.floor(seconds / SECONDS_PER_MINUTE), "minute");
  }
  const hours = HOURS.format(seconds / SECONDS_PER_HOUR);
  return hours === "1" ? "1 hour" : `${hours} hours`;
}
