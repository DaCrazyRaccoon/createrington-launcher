import {
  useEffect,
  useRef,
  useState,
  type ImgHTMLAttributes,
  type SyntheticEvent,
} from "react";
import { cn } from "@createrington/ui";

const ANIMATED = /\.gif(?:$|[?#])/i;
const ROW = ".group\\/art";

interface StillImageProps extends ImgHTMLAttributes<HTMLImageElement> {
  src: string;
}

export function StillImage({
  src,
  className,
  onLoad,
  onError,
  ...props
}: StillImageProps) {
  const frame = useRef<HTMLSpanElement>(null);
  const still = useRef<HTMLCanvasElement>(null);
  const [hovered, setHovered] = useState(false);
  const animated = ANIMATED.test(src);

  useEffect(() => {
    const own = frame.current;
    if (!animated || !own) return;
    const row = own.parentElement?.closest(ROW) ?? own;
    const enter = () => setHovered(true);
    const leave = () => setHovered(false);
    row.addEventListener("pointerenter", enter);
    row.addEventListener("pointerleave", leave);
    return () => {
      row.removeEventListener("pointerenter", enter);
      row.removeEventListener("pointerleave", leave);
    };
  }, [animated]);

  if (!animated) {
    return (
      <img
        src={src}
        className={className}
        onLoad={onLoad}
        onError={onError}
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
    onLoad?.(event);
  }

  return (
    <span ref={frame} className="contents">
      <img
        src={src}
        className="hidden"
        onLoad={drawFirstFrame}
        onError={onError}
        {...props}
      />
      {hovered && <img src={src} className={className} {...props} />}
      <canvas
        ref={still}
        aria-hidden
        className={cn(className, hovered && "hidden")}
      />
    </span>
  );
}
