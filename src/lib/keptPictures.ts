export interface PictureKeeper {
  keep: (src: string, most: number) => void;
  holds: (src: string) => boolean;
  knows: (src: string) => boolean;
}

export function pictureKeeper(): PictureKeeper {
  const held = new Map<string, HTMLImageElement>();
  const known = new Set<string>();

  return {
    keep(src, most) {
      known.add(src);
      const picture = held.get(src);
      held.delete(src);
      if (picture) {
        held.set(src, picture);
      } else {
        const fresh = new Image();
        fresh.src = src;
        held.set(src, fresh);
      }
      for (const oldest of held.keys()) {
        if (held.size <= most) break;
        held.delete(oldest);
      }
    },
    holds(src) {
      return held.has(src);
    },
    knows(src) {
      return known.has(src);
    },
  };
}
