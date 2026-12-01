import { useState, type SyntheticEvent } from "react";
import { cn } from "@createrington/ui";
import { isLegacySkin, legacyHatIsDrawn } from "@/lib/skin";

const FACE = "top-[-100%] left-[-100%]";
const HAT = "top-[-100%] left-[-500%]";

function hatIsDrawn(skin: HTMLImageElement): boolean {
  const { naturalWidth: width, naturalHeight: height } = skin;
  if (!isLegacySkin(width, height)) {
    return true;
  }
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) {
    return true;
  }
  context.drawImage(skin, 0, 0);
  try {
    const { data } = context.getImageData(0, 0, width, height);
    return legacyHatIsDrawn(data, width, height);
  } catch {
    return true;
  }
}

interface LayerProps {
  skinUrl: string;
  className: string;
  onLoad?: (event: SyntheticEvent<HTMLImageElement>) => void;
}

function Layer({ skinUrl, className, onLoad }: LayerProps) {
  // Without crossOrigin the canvas of hatIsDrawn is tainted, its pixels cannot be read and the
  // hat of an old skin is always drawn.
  return (
    <img
      src={skinUrl}
      alt=""
      crossOrigin="anonymous"
      draggable={false}
      onLoad={onLoad}
      className={cn(
        "pointer-events-none absolute h-auto w-[800%] max-w-none [image-rendering:pixelated]",
        className,
      )}
    />
  );
}

interface PlayerHeadProps {
  skinUrl: string | null;
  className?: string;
}

export function PlayerHead({ skinUrl, className }: PlayerHeadProps) {
  const [hatOf, setHatOf] = useState<string | null>(null);

  return (
    <div
      className={cn(
        "bg-muted relative size-12 shrink-0 overflow-hidden rounded",
        className,
      )}
    >
      {skinUrl && (
        <>
          <Layer
            skinUrl={skinUrl}
            className={FACE}
            onLoad={(event) =>
              setHatOf(hatIsDrawn(event.currentTarget) ? skinUrl : null)
            }
          />
          {hatOf === skinUrl && <Layer skinUrl={skinUrl} className={HAT} />}
        </>
      )}
    </div>
  );
}
