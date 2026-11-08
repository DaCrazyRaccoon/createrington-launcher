import type { ComponentProps, ReactNode } from "react";
import { cn } from "@createrington/ui";

const TILE = "group flex w-full min-w-0 flex-col gap-1.5 text-left";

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
      {...props}
    >
      <span className={FRAME}>{picture}</span>
      <span className="flex min-w-0 flex-col">
        {name !== undefined && (
          <span className="truncate text-[13.5px] leading-[18px] font-medium">
            {name}
          </span>
        )}
        <span className={CAPTION}>{caption}</span>
      </span>
    </button>
  );
}
