import type { CSSProperties } from "react";
import { cn } from "@createrington/ui";

const FACE_POSITION = "14.2857% 14.2857%";
const HAT_POSITION = "71.4286% 14.2857%";

function layer(skinUrl: string, position: string): CSSProperties {
  return {
    backgroundImage: `url("${skinUrl}")`,
    backgroundSize: "800% auto",
    backgroundPosition: position,
    imageRendering: "pixelated",
  };
}

interface PlayerHeadProps {
  skinUrl: string | null;
  className?: string;
}

export function PlayerHead({ skinUrl, className }: PlayerHeadProps) {
  return (
    <div
      className={cn(
        "bg-muted relative size-12 shrink-0 overflow-hidden rounded",
        className,
      )}
    >
      {skinUrl && (
        <>
          <div
            className="absolute inset-0"
            style={layer(skinUrl, FACE_POSITION)}
          />
          <div
            className="absolute inset-0"
            style={layer(skinUrl, HAT_POSITION)}
          />
        </>
      )}
    </div>
  );
}
