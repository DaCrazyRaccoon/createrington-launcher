import { Button } from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { MainAction } from "../hooks/use-main-action";
import type { Session } from "../hooks/use-session";
import { openLogFolder } from "../lib/logs";
import { Notice } from "./Notice";

interface MainNoticeProps {
  action: MainAction;
  session: Session;
  appReachable: boolean;
  updateError: string | null;
}

export function MainNotice({
  action,
  session,
  appReachable,
  updateError,
}: MainNoticeProps) {
  if (action.outcome?.kind === "crashed") {
    return (
      <Notice title="The game crashed">
        <Button
          variant="outline"
          size="sm"
          onClick={() => openLogFolder().catch(() => undefined)}
        >
          <FolderOpen />
          Open log folder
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
  if (updateError) return <Notice title={updateError} />;
  return null;
}
