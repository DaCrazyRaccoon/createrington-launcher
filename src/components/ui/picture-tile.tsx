import type { ComponentProps, ReactNode } from "react";
import { cn } from "@createrington/ui";

const TEXT_GAP = 6;
const NAME_LINE = 18;
const CAPTION_LINE = 16;

export const PICTURE_TILE_TEXT_HEIGHT = {
  caption: TEXT_GAP + CAPTION_LINE,
  nameAndCaption: TEXT_GAP + NAME_LINE + CAPTION_LINE,
} as const;

const TILE = "group flex w-full min-w-0 flex-col text-left";

const FRAME =
  "bg-background relative block aspect-video w-full overflow-hidden rounded-md outline-2 -outline-offset-2 outline-transparent ring-edge ring-1 transition-[outline-color] group-hover:outline-foreground/35 group-focus-visible:outline-focus group-disabled:outline-transparent";

const CAPTION =
  "text-muted-foreground group-hover:text-foreground group-disabled:text-muted-foreground truncate text-xs tabular-nums transition-colors";

interface PictureTileProps extends Omit<ComponentProps<"button">, "name"> {
  label: string;
  picture: ReactNode;
  name?: string;
  caption: string;
}

export function PictureTile({
  label,
  picture,
  name,
  caption,
  className,
  type = "button",
  ...props
}: PictureTileProps) {
  return (
    <button
      type={type}
      aria-label={label}
      className={cn(TILE, className)}
      style={{ gap: TEXT_GAP }}
      {...props}
    >
      <span className={FRAME}>{picture}</span>
      <span className="flex min-w-0 flex-col">
        {name !== undefined && (
          <span
            className="truncate text-[13.5px] font-medium"
            style={{ lineHeight: `${NAME_LINE}px` }}
          >
            {name}
          </span>
        )}
        <span className={CAPTION} style={{ lineHeight: `${CAPTION_LINE}px` }}>
          {caption}
        </span>
      </span>
    </button>
  );
}
