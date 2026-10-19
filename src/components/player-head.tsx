import { cn } from "@createrington/ui";

const FACE = "top-[-100%] left-[-100%]";
const HAT = "top-[-100%] left-[-500%]";

interface LayerProps {
  skinUrl: string;
  className: string;
}

function Layer({ skinUrl, className }: LayerProps) {
  return (
    <img
      src={skinUrl}
      alt=""
      draggable={false}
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
  return (
    <div
      className={cn(
        "bg-muted relative size-12 shrink-0 overflow-hidden rounded",
        className,
      )}
    >
      {skinUrl && (
        <>
          <Layer skinUrl={skinUrl} className={FACE} />
          <Layer skinUrl={skinUrl} className={HAT} />
        </>
      )}
    </div>
  );
}
