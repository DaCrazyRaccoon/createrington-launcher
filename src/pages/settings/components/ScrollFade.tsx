import { cn } from "@createrington/ui";

const SIDES = {
  top: "top-0 bg-linear-to-b",
  under: "top-full bg-linear-to-b",
  bottom: "bottom-0 bg-linear-to-t",
} as const;

interface ScrollFadeProps {
  side: keyof typeof SIDES;
  colour: string;
  shown: boolean;
}

export function ScrollFade({ side, colour, shown }: ScrollFadeProps) {
  return (
    <div
      className={cn(
        "pointer-events-none absolute inset-x-0 z-10 h-8 to-transparent transition-opacity duration-150 motion-reduce:transition-none",
        SIDES[side],
        colour,
        !shown && "opacity-0",
      )}
    />
  );
}
