import { t } from "@lingui/core/macro";
import { Button, Progress } from "@createrington/ui";
import type { MainAction } from "@/hooks/use-main-action";
import { percent, progressFigures } from "@/lib/main-action";

interface ActionBarProps {
  action: MainAction;
}

export function ActionBar({ action }: ActionBarProps) {
  const { progress } = action;
  if (!progress || !action.working) return null;
  const figures = progressFigures(progress);

  return (
    <div className="border-border relative flex h-23 shrink-0 items-center gap-6 border-t px-6">
      <div className="min-w-0 flex-1">
        <div className="mb-2 flex justify-between gap-3">
          <span>{progress.label}</span>
          {figures && (
            <span className="text-muted-foreground whitespace-nowrap tabular-nums">
              {figures}
            </span>
          )}
        </div>
        <Progress value={percent(progress)} />
      </div>
      {action.cancellable && (
        <Button variant="outline" className="mb-1" onClick={action.cancel}>
          {t`Cancel`}
        </Button>
      )}
    </div>
  );
}
