export interface GrowingTrack {
  width: number;
  grow?: number;
}

function growOf(track: GrowingTrack) {
  return track.grow ?? 1;
}

export function trackWidths(tracks: GrowingTrack[], reserved = 0) {
  const minWidth = tracks.reduce((sum, track) => sum + track.width, reserved);
  const growth = tracks.reduce((sum, track) => sum + growOf(track), 0);
  const widths = tracks.map((track) =>
    growOf(track) > 0
      ? `calc(${track.width}px + max(0px, 100cqw - ${minWidth}px) * ${growOf(track) / growth})`
      : `${track.width}px`,
  );
  return { minWidth, widths };
}

export function tileColumns(minWidth: number) {
  return {
    gridTemplateColumns: `repeat(auto-fill, minmax(min(${minWidth}px, 100%), 1fr))`,
  };
}
