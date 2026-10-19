import { useRef, type ImgHTMLAttributes, type SyntheticEvent } from "react";
import { cn } from "@createrington/ui";

const ANIMATED = /\.(?:gif|webp)$/i;

function mayMove(src: string) {
  try {
    const url = new URL(src, window.location.href);
    return [url.pathname, url.searchParams.get("entry") ?? ""].some((name) =>
      ANIMATED.test(name),
    );
  } catch {
    return false;
  }
}

interface StillImageProps extends ImgHTMLAttributes<HTMLImageElement> {
  src: string;
}

export function StillImage({
  src,
  className,
  onLoad,
  ...props
}: StillImageProps) {
  const still = useRef<HTMLCanvasElement>(null);

  if (!mayMove(src)) {
    return <img src={src} className={className} onLoad={onLoad} {...props} />;
  }

  function drawFirstFrame(event: SyntheticEvent<HTMLImageElement>) {
    const image = event.currentTarget;
    const canvas = still.current;
    if (canvas) {
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      canvas.getContext("2d")?.drawImage(image, 0, 0);
    }
    onLoad?.(event);
  }

  return (
    <span className="group/art contents">
      <img
        src={src}
        className={cn(className, "hidden group-hover/art:block")}
        onLoad={drawFirstFrame}
        {...props}
      />
      <canvas
        ref={still}
        aria-hidden
        className={cn(className, "group-hover/art:hidden")}
      />
    </span>
  );
}
