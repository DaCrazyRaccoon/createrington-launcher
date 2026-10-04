import { Button, Progress } from "@createrington/ui";
import type { MainAction } from "../hooks/use-main-action";
import { megabytes, percent } from "../lib/mainAction";

interface ActionBarProps {
  action: MainAction;
}

export function ActionBar({ action }: ActionBarProps) {
  const { progress, line } = action;

  return (
    <div className="border-border relative flex h-23 shrink-0 items-center gap-6 border-t px-6">
      {progress ? (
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
      ) : (
        <div className="min-w-0 flex-1">
          <p className="text-base font-semibold">{line.title}</p>
          <p className="text-muted-foreground">{line.text}</p>
        </div>
      )}
      {action.cancellable && (
        <Button variant="outline" className="mb-1" onClick={action.cancel}>
          Cancel
        </Button>
      )}
      {action.kept && action.latest && !action.busy && (
        <Button variant="outline" className="mb-1" onClick={action.update}>
          Update
        </Button>
      )}
      <Button
        className="mb-1 h-14 min-w-55 px-8 text-2xl"
        disabled={action.busy}
        onClick={action.run}
      >
        {action.label}
      </Button>
    </div>
  );
}
