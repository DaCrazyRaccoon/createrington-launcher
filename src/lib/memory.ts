import { t } from "@lingui/core/macro";
import { numberLabel } from "./format";

const MB_PER_GB = 1024;
const ONE_DECIMAL_AT_MOST: Intl.NumberFormatOptions = {
  maximumFractionDigits: 1,
};

export function gigabytes(memoryMb: number): string {
  const amount = numberLabel(memoryMb / MB_PER_GB, ONE_DECIMAL_AT_MOST);
  return t`${amount} GB`;
}
