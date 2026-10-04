import { cn } from "@createrington/ui";
import { loadingLine, loadingPercent, type LoadingStep } from "../lib/loading";

interface LoadingBarProps {
  step: LoadingStep | null;
}

export function LoadingBar({ step }: LoadingBarProps) {
  const percent = step ? loadingPercent(step) : 0;
  const line = step ? loadingLine(step) : "";

  return (
    <div className={cn("flex w-full flex-col gap-3", !step && "invisible")}>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-valuetext={line}
        className="border-foreground h-4.5 w-full border-2 p-0.5"
      >
        <div
          className="bg-foreground h-full transition-[width] duration-500 ease-out motion-reduce:transition-none"
          style={{ width: `${percent}%` }}
        />
      </div>
      <p className="text-muted-foreground min-h-5 text-[13px]">{line}</p>
    </div>
  );
}
