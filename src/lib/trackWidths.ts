export interface GrowingTrack {
  width: number;
  grow?: number;
}

export function trackWidths(tracks: GrowingTrack[], reserved = 0) {
  const minWidth = tracks.reduce((sum, track) => sum + track.width, reserved);
  const growth = tracks.reduce((sum, track) => sum + (track.grow ?? 0), 0);
  const widths = tracks.map((track) =>
    track.grow
      ? `calc(${track.width}px + max(0px, 100cqw - ${minWidth}px) * ${track.grow / growth})`
      : `${track.width}px`,
  );
  return { minWidth, widths };
}
