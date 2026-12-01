import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import {
  ExternalLink,
  FolderOpen,
  Share2,
  ToggleLeft,
  Wrench,
} from "lucide-react";
import { useInstance } from "@/hooks/use-instance";
import { openContentFolder } from "@/lib/contents";
import { crashText, isFlagRefusal } from "@/lib/crash";
import { hookFailureText, hookFailureTitle } from "@/lib/hooks";
import type { ManualFile } from "@/lib/install";
import { flagsInEffect } from "@/lib/jvm";
import { openPage } from "@/components/open-page";
import { openLogFolder } from "@/lib/logs";
import { showFailure } from "@/components/toasts/show";
import { LogShareResult } from "@/components/log-share-result";
import { Notice } from "@/components/ui/notice";
import { RetryButton } from "@/components/ui/retry-button";

const MANUAL_TEXT = msg`Their authors have disabled third-party downloads. Download each file from its page into the listed folder, then try again.`;

function crashNoticeTextOf(crash: string): string {
  return t({
    message: `${crash} Share log uploads the log of your last game to mclo.gs, where anyone with the link can read it.`,
    comment: "The placeholder is a sentence that says why the game crashed",
  });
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
      {files.map((file) => {
        const fileName = file.name;
        const folder = file.folder;
        return (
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
              aria-label={t`Open the page of ${fileName}`}
              disabled={file.pageUrl === null}
              onClick={() => {
                if (file.pageUrl) openPage(file.pageUrl);
              }}
            >
              <ExternalLink />
              {t({
                message: "Page",
                comment: "Button: opens the file's page on its site",
              })}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              aria-label={t`Open the ${folder} folder`}
              onClick={() => {
                openContentFolder(instance, file.folder).catch(showFailure);
              }}
            >
              <FolderOpen />
              {t({
                message: "Files",
                comment: "Button: opens the folder the file goes into",
              })}
            </Button>
          </li>
        );
      })}
    </ul>
  );
}

export function MainNotice() {
  const { instance, action, share, options, session, profile } = useInstance();
  if (action.outcome?.kind === "crashed") {
    const sharing = share.state.status === "sharing";
    return (
      <Notice
        title={t`Game crashed`}
        text={crashNoticeTextOf(crashText(action.outcome))}
        detail={<LogShareResult state={share.state} />}
      >
        {isFlagRefusal(action.outcome.cause) && (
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
            {t`Disable arguments`}
          </Button>
        )}
        <Button
          variant="outline"
          size="sm"
          disabled={sharing}
          onClick={share.share}
        >
          <Share2 />
          {sharing ? t`Sharing` : t`Share log`}
        </Button>
        <Button
          variant="outline"
          size="sm"
          onClick={() => openLogFolder().catch(showFailure)}
        >
          <FolderOpen />
          {t`Open logs`}
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={action.busy}
          onClick={action.repair}
        >
          <Wrench />
          {t({
            message: "Repair",
            comment: "Button: repairs the instance's files",
          })}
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
          title={t`Manual downloads required`}
          text={i18n._(MANUAL_TEXT)}
          detail={<ManualFiles instance={instance.id} files={manual} />}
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
  if (!profile.appReachable) {
    return (
      <Notice title={t`Could not reach Createrington`}>
        <Button
          variant="outline"
          size="sm"
          disabled={session.retrying}
          onClick={session.retryApp}
        >
          {session.retrying ? t`Trying again` : t`Try again`}
        </Button>
      </Notice>
    );
  }
  return null;
}
