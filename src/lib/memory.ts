const MB_PER_GB = 1024;

export function gigabytes(memoryMb: number): string {
  return `${Number((memoryMb / MB_PER_GB).toFixed(1))} GB`;
}
