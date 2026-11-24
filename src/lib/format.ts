const BYTES_PER_KB = 1000;
const BYTES_PER_MB = 1_000_000;
const BYTES_PER_GB = 1_000_000_000;
const ROUNDS_UP_TO_NEXT_UNIT = 0.9995;
const WHOLE_FROM = 9.95;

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
