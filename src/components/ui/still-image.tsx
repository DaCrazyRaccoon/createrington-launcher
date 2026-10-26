import {
  useRef,
  useState,
  type ImgHTMLAttributes,
  type SyntheticEvent,
} from "react";
import { cn } from "@createrington/ui";
import { mayMove } from "@/lib/images";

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
  const [loaded, setLoaded] = useState(false);
  const appearing = cn(
    "transition-opacity duration-150 motion-reduce:transition-none",
    !loaded && "opacity-0",
  );

  if (!mayMove(src, window.location.href)) {
    return (
      <img
        src={src}
        className={cn(className, appearing)}
        onLoad={(event) => {
          setLoaded(true);
          onLoad?.(event);
        }}
        {...props}
      />
    );
  }

  function drawFirstFrame(event: SyntheticEvent<HTMLImageElement>) {
    const image = event.currentTarget;
    const canvas = still.current;
    if (canvas) {
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      canvas.getContext("2d")?.drawImage(image, 0, 0);
    }
    setLoaded(true);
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
        className={cn(className, "group-hover/art:hidden", appearing)}
      />
    </span>
  );
}
