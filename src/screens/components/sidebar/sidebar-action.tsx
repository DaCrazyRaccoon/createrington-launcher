import { i18n } from "@lingui/core";
import { Button, cn, Progress } from "@createrington/ui";
import { Download, ExternalLink, Play, Square } from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import { percentLabel } from "@/lib/format";
import { BANNED_HINT, percent, PLAYING_HINT } from "@/lib/main-action";
import { Hint } from "@/components/ui/hint";

function actionIcon(action: MainAction) {
  if (action.playing) return <Square />;
  if (action.refusal === "apply") return <ExternalLink />;
  return action.action === "play" ? <Play /> : <Download />;
}

interface SidebarActionProps {
  action: MainAction;
  collapsed: boolean;
  blocked: boolean;
  onStop: () => void;
}

export function SidebarAction({
  action,
  collapsed,
  blocked,
  onStop,
}: SidebarActionProps) {
  if (action.working && action.progress) {
    const done = percent(action.progress);
    return (
      <div className="text-muted-foreground flex h-11 items-center justify-center gap-2 px-2 text-xs tabular-nums">
        {!collapsed && <Progress value={done} className="h-1.5 flex-1" />}
        <span>{percentLabel(done / 100)}</span>
      </div>
    );
  }
  const banned = action.refusal === "banned";
  return (
    <Hint
      text={
        blocked
          ? i18n._(PLAYING_HINT)
          : banned
            ? i18n._(BANNED_HINT)
            : action.label
      }
      side="right"
      when={() => collapsed || blocked || banned}
    >
      <span className={cn("mb-1 flex flex-col", !collapsed && "mx-1.5")}>
        <Button
          tone={action.playing ? "destructive" : undefined}
          aria-label={collapsed ? action.label : undefined}
          aria-disabled={banned || undefined}
          className={cn(
            "h-10 text-lg",
            collapsed && "px-0",
            banned && "opacity-60",
          )}
          disabled={
            blocked || (action.busy && !action.playing) || action.backingUp
          }
          onClick={action.playing ? onStop : banned ? undefined : action.run}
        >
          {!collapsed && action.label}
          {collapsed && actionIcon(action)}
        </Button>
      </span>
    </Hint>
  );
}
