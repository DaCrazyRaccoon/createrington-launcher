const MB_PER_GB = 1024;

export function gigabytes(memoryMb: number): string {
  return `${memoryMb / MB_PER_GB} GB`;
}
