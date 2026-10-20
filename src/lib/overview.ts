import type { ReleaseGame } from "./install";
import { LOADER_NAMES } from "./library";

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const HOURS: Intl.NumberFormatOptions = {
  minimumFractionDigits: 0,
  maximumFractionDigits: 1,
};

export function gameDetails(game: ReleaseGame | null): string | null {
  if (!game) return null;
  const minecraft = `Minecraft ${game.minecraftVersion}`;
  if (!game.loader) return minecraft;
  const loader = LOADER_NAMES[game.loader];
  const named = game.loaderVersion ? `${loader} ${game.loaderVersion}` : loader;
  return `${named} · ${minecraft}`;
}

export function playedLabel(seconds: number): string {
  if (seconds < SECONDS_PER_MINUTE) return "Under a minute";
  if (seconds < SECONDS_PER_HOUR) {
    const minutes = Math.floor(seconds / SECONDS_PER_MINUTE);
    return minutes === 1 ? "1 minute" : `${minutes} minutes`;
  }
  const hours = (seconds / SECONDS_PER_HOUR).toLocaleString(undefined, HOURS);
  return hours === "1" ? "1 hour" : `${hours} hours`;
}
