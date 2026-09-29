import type { CSSProperties } from "react";

const FACE_POSITION = "14.2857% 14.2857%";
const HAT_POSITION = "71.4286% 14.2857%";

function layer(skinUrl: string, position: string): CSSProperties {
  return {
    backgroundImage: `url("${skinUrl}")`,
    backgroundSize: "800% 800%",
    backgroundPosition: position,
    imageRendering: "pixelated",
  };
}

interface PlayerHeadProps {
  skinUrl: string | null;
}

export function PlayerHead({ skinUrl }: PlayerHeadProps) {
  return (
    <div className="bg-muted relative size-12 overflow-hidden rounded">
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
