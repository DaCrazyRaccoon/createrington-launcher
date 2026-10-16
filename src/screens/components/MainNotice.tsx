import { Button } from "@createrington/ui";
import { FolderOpen, Share2, Wrench } from "lucide-react";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Session } from "@/hooks/use-session";
import { crashText } from "@/lib/crash";
import { openLogFolder } from "@/lib/logs";
import { LogShareResult } from "@/components/log-share-result";
import { Notice } from "@/components/ui/notice";

const SHARE_NOTE =
  "Share log uploads the game log to mclo.gs, where anyone with the link can read it.";

interface MainNoticeProps {
  action: MainAction;
  share: LogShare;
  session: Session;
  appReachable: boolean;
}

export function MainNotice({
  action,
  share,
  session,
  appReachable,
}: MainNoticeProps) {
  if (action.outcome?.kind === "crashed") {
    const sharing = share.state.status === "sharing";
    return (
      <Notice
        title="The game crashed"
        text={`${crashText(action.outcome)} ${SHARE_NOTE}`}
        detail={<LogShareResult state={share.state} />}
      >
        <Button
          variant="outline"
          size="sm"
          disabled={sharing}
          onClick={share.share}
        >
          <Share2 />
          {sharing ? "Sharing" : "Share log"}
        </Button>
        <Button
          variant="outline"
          size="sm"
          onClick={() => openLogFolder().catch(() => undefined)}
        >
          <FolderOpen />
          Open log folder
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={action.busy}
          onClick={action.repair}
        >
          <Wrench />
          Repair
        </Button>
      </Notice>
    );
  }
  if (action.outcome?.kind === "failed") {
    return (
      <Notice title={action.outcome.message}>
        <Button variant="outline" size="sm" onClick={action.retry}>
          Try again
        </Button>
      </Notice>
    );
  }
  if (!appReachable) {
    return (
      <Notice title="Could not reach Createrington">
        <Button
          variant="outline"
          size="sm"
          disabled={session.retrying}
          onClick={session.retryApp}
        >
          {session.retrying ? "Trying again" : "Try again"}
        </Button>
      </Notice>
    );
  }
  return null;
}
