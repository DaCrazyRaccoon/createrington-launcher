import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Button, cn } from "@createrington/ui";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { updateShare, updateStage } from "@/lib/announce";
import type { LauncherInfo } from "@/lib/launcher";
import {
  failureOf,
  isDownloadOffered,
  isInstalling,
  isSaving,
  progressOf,
  savedLine,
  updateProgressLine,
} from "@/lib/update";
import { closeWindow } from "@/lib/window";
import { Gate } from "@/screens/gate";

const REQUIRED_HINT = msg`This version is no longer supported. Update to continue.`;
const CHECKING_LABEL = msg`Checking for updates`;
const NOT_FOUND_HINT = msg`Could not find the update. Check your connection and try again.`;
const DOWNLOAD_LABEL = msg`Download installer`;
const MANUAL_HINT = msg`This launcher cannot update itself. Install the downloaded package, then reopen the launcher.`;

interface RequiredUpdateScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
}

export function RequiredUpdateScreen({
  info,
  update,
}: RequiredUpdateScreenProps) {
  const { available, checking } = update;
  const installing = isInstalling(available);
  const saving = isSaving(available);
  const busy = installing || saving;
  const progress = progressOf(available);
  const failure = failureOf(available);
  const notFound = available === null && !checking;
  const stuck = failure !== null && !available?.manual;
  const downloadable = stuck && isDownloadOffered(available);
  const hint = available?.manual
    ? i18n._(MANUAL_HINT)
    : notFound
      ? i18n._(NOT_FOUND_HINT)
      : "";
  const version = available?.version ?? "";
  const detail = busy
    ? updateProgressLine(progress, saving)
    : (failure ?? savedLine(available) ?? hint);
  const failed = failure !== null || notFound;
  useProgressAnnouncement(
    busy ? updateStage(progress, saving) : null,
    busy ? updateShare(progress) : null,
  );

  return (
    <Gate info={info} update={update} loading={false}>
      <h1 className="text-xl font-semibold">{t`Update required`}</h1>
      <p className="text-foreground/85 text-[15px] leading-relaxed">
        {i18n._(REQUIRED_HINT)}
      </p>
      <div className="flex w-full flex-col gap-1.5">
        {available ? (
          <Button
            className="h-12 w-full text-base"
            disabled={busy}
            onClick={update.install}
          >
            {installing
              ? t`Updating`
              : saving
                ? t`Downloading`
                : available.manual
                  ? t`Download ${version}`
                  : stuck
                    ? t`Try again`
                    : t`Update to ${version}`}
          </Button>
        ) : (
          <Button
            className="h-12 w-full text-base"
            disabled={checking}
            onClick={update.recheck}
          >
            {checking ? i18n._(CHECKING_LABEL) : t`Try again`}
          </Button>
        )}
        <p
          aria-live={busy ? "off" : "polite"}
          className={
            failed
              ? "text-destructive line-clamp-2 min-h-8 text-xs"
              : "text-muted-foreground line-clamp-2 min-h-8 text-xs break-words"
          }
        >
          {detail}
        </p>
        <button
          type="button"
          tabIndex={downloadable ? 0 : -1}
          aria-hidden={!downloadable}
          className={cn(
            "text-muted-foreground hover:text-foreground h-5 self-start text-xs underline underline-offset-2",
            !downloadable && "invisible",
          )}
          onClick={update.download}
        >
          {i18n._(DOWNLOAD_LABEL)}
        </button>
      </div>
      <Button
        variant="outline"
        size="sm"
        className="mb-1"
        onClick={() => closeWindow().catch(() => undefined)}
      >
        {t`Close launcher`}
      </Button>
    </Gate>
  );
}
