import { Button } from "@createrington/ui";
import {
  ExternalLink,
  FolderOpen,
  Share2,
  ToggleLeft,
  Wrench,
} from "lucide-react";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Session } from "@/hooks/use-session";
import { openContentFolder } from "@/lib/contents";
import { crashText, refusedFlags } from "@/lib/crash";
import { hookFailureText, hookFailureTitle } from "@/lib/hooks";
import type { ManualFile } from "@/lib/install";
import { flagsInEffect } from "@/lib/jvm";
import { openPage } from "@/lib/links";
import { openLogFolder } from "@/lib/logs";
import { showFailure } from "@/lib/toasts";
import { LogShareResult } from "@/components/log-share-result";
import { Notice } from "@/components/ui/notice";
import { RetryButton } from "@/components/ui/retry-button";

const SHARE_NOTE =
  "Share log uploads the game log to mclo.gs, where anyone with the link can read it.";
const MANUAL_TEXT =
  "Their authors do not allow launchers to download them. Download each file from its page into the folder named, then try again.";

interface MainNoticeProps {
  instance: string;
  action: MainAction;
  share: LogShare;
  options: OptionsForm;
  session: Session;
  appReachable: boolean;
}

function ManualFiles({
  instance,
  files,
}: {
  instance: string;
  files: ManualFile[];
}) {
  return (
    <ul className="flex max-h-44 flex-col gap-1 overflow-y-auto text-[13px]">
      {files.map((file) => (
        <li
          key={`${file.folder}/${file.name}`}
          className="grid h-8 grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-2"
        >
          <span className="flex min-w-0 items-baseline gap-1.5">
            <span className="truncate font-medium">{file.name}</span>
            <span className="text-muted-foreground shrink-0 text-xs">
              {file.folder}/
            </span>
          </span>
          <Button
            variant="ghost"
            size="sm"
            aria-label={`Open the page of ${file.name}`}
            disabled={file.pageUrl === null}
            onClick={() => {
              if (file.pageUrl) openPage(file.pageUrl);
            }}
          >
            <ExternalLink />
            Page
          </Button>
          <Button
            variant="ghost"
            size="sm"
            aria-label={`Open the ${file.folder} folder`}
            onClick={() => {
              openContentFolder(instance, file.folder).catch(showFailure);
            }}
          >
            <FolderOpen />
            Folder
          </Button>
        </li>
      ))}
    </ul>
  );
}

export function MainNotice({
  instance,
  action,
  share,
  options,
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
        {refusedFlags(action.outcome.cause) && (
          <Button
            variant="outline"
            size="sm"
            disabled={
              action.busy ||
              !options.stored ||
              flagsInEffect(options.stored.jvm) === ""
            }
            onClick={options.turnFlagsOff}
          >
            <ToggleLeft />
            Turn off arguments
          </Button>
        )}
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
          onClick={() => openLogFolder().catch(showFailure)}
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
  if (action.outcome?.kind === "hook") {
    const { failure } = action.outcome;
    return (
      <Notice
        title={hookFailureTitle(failure)}
        text={hookFailureText(failure)}
        detail={
          failure.output !== "" && (
            <pre className="bg-muted/40 border-border max-h-40 overflow-auto rounded-lg border px-3 py-2 font-mono text-xs break-all whitespace-pre-wrap">
              {failure.output}
            </pre>
          )
        }
      >
        {failure.hook !== "post-exit" && (
          <RetryButton at={null} onClick={action.retry} />
        )}
      </Notice>
    );
  }
  if (action.outcome?.kind === "failed") {
    const manual = action.outcome.manual;
    if (manual.length > 0) {
      return (
        <Notice
          title="Some files need a manual download"
          text={MANUAL_TEXT}
          detail={<ManualFiles instance={instance} files={manual} />}
        >
          <RetryButton at={action.outcome.retryAt} onClick={action.retry} />
        </Notice>
      );
    }
    return (
      <Notice title={action.outcome.message}>
        <RetryButton at={action.outcome.retryAt} onClick={action.retry} />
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
