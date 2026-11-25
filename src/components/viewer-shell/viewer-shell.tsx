import { useRef, type ReactNode, type RefObject } from "react";
import type { CanvasKeys } from "@/lib/viewerKeys";
import { useViewerKeys } from "@/components/viewer-shell/use-viewer-keys";

interface ViewerShellProps {
  label: string;
  previous: (() => void) | null;
  next: (() => void) | null;
  onClose: () => void;
  layered?: boolean;
  canvas?: RefObject<CanvasKeys | null>;
  children: ReactNode;
}

export function ViewerShell({
  label,
  previous,
  next,
  onClose,
  layered = false,
  canvas,
  children,
}: ViewerShellProps) {
  const dialog = useRef<HTMLDivElement>(null);

  useViewerKeys(dialog, { previous, next, close: onClose, layered, canvas });

  return (
    <div
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label={label}
      tabIndex={-1}
      className="bg-background fixed inset-x-0 top-9 bottom-0 z-50 flex flex-col text-sm outline-none"
    >
      {children}
    </div>
  );
}
