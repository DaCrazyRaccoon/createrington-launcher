import { Button, Progress } from "@createrington/ui";
import type { MainAction } from "../hooks/use-main-action";
import { megabytes, percent } from "../lib/mainAction";

interface ActionBarProps {
  action: MainAction;
}

export function ActionBar({ action }: ActionBarProps) {
  const { progress } = action;
  if (!progress || !action.working) return null;

  return (
    <div className="border-border relative flex h-23 shrink-0 items-center gap-6 border-t px-6">
      <div className="min-w-0 flex-1">
        <div className="mb-2 flex justify-between gap-3">
          <span>{progress.label}</span>
          {progress.total > 0 && (
            <span className="text-muted-foreground whitespace-nowrap tabular-nums">
              {megabytes(progress.done)} of {megabytes(progress.total)} MB
            </span>
          )}
        </div>
        <Progress value={percent(progress)} />
      </div>
      {action.cancellable && (
        <Button variant="outline" className="mb-1" onClick={action.cancel}>
          Cancel
        </Button>
      )}
    </div>
  );
}
