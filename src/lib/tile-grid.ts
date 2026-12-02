export interface TileGridSizes {
  minTileWidth: number;
  gap: number;
  captionHeight: number;
}

export interface TileGridShape {
  columns: number;
  rows: number;
  rowHeight: number;
}

const PICTURE_RATIO = 9 / 16;

export function tileGridShape(
  width: number,
  count: number,
  { minTileWidth, gap, captionHeight }: TileGridSizes,
): TileGridShape {
  const columns = Math.max(1, Math.floor((width + gap) / (minTileWidth + gap)));
  const tileWidth = (width - (columns - 1) * gap) / columns;
  return {
    columns,
    rows: Math.ceil(count / columns),
    rowHeight: Math.round(tileWidth * PICTURE_RATIO + captionHeight),
  };
}
