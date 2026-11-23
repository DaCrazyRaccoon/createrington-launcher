import { cloneElement, type MouseEvent, type ReactElement } from "react";
import { cn } from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { Hint } from "@/components/ui/hint";

const BLOCKED = "aria-disabled:cursor-not-allowed! aria-disabled:opacity-50";

interface Blockable {
  className?: string;
  "aria-disabled"?: boolean | "true" | "false";
  onClickCapture?: (event: MouseEvent) => void;
}

interface BlockedProps {
  reason: string | null;
  side?: "top" | "right";
  wrapped?: boolean;
  children: ReactElement<Blockable>;
}

function swallow(event: MouseEvent) {
  event.preventDefault();
  event.stopPropagation();
}

export function Blocked({
  reason,
  side = "top",
  wrapped = false,
  children,
}: BlockedProps) {
  const blocked = reason !== null;
  const text = useLastShown(reason) ?? "";
  const control = cloneElement(children, {
    className: cn(children.props.className, BLOCKED),
    ...(blocked && { "aria-disabled": true, onClickCapture: swallow }),
  });

  return (
    <Hint text={text} side={side} when={() => blocked}>
      {wrapped ? <span className="inline-flex">{control}</span> : control}
    </Hint>
  );
}
