export interface PictureKeeper {
  keep: (src: string, most: number) => void;
  has: (src: string) => boolean;
}

export function pictureKeeper(): PictureKeeper {
  const kept = new Map<string, HTMLImageElement>();

  return {
    keep(src, most) {
      const known = kept.get(src);
      kept.delete(src);
      if (known) {
        kept.set(src, known);
      } else {
        const picture = new Image();
        picture.src = src;
        kept.set(src, picture);
      }
      for (const oldest of kept.keys()) {
        if (kept.size <= most) break;
        kept.delete(oldest);
      }
    },
    has(src) {
      return kept.has(src);
    },
  };
}
