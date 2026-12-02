import { useState } from "react";
import { Eraser, Trash2 } from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { sizeLabel } from "@/lib/format";
import {
  freeable,
  partLabel,
  removeOldLogs,
  removeUnused,
} from "@/lib/storage";
import { showFailure, showSaved } from "@/components/toasts/show";
import { SETTINGS } from "@/lib/settings-search";
import { cacheHint, webCacheLaterText } from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/busy-button";
import { ClearCacheDialog } from "@/pages/settings/components/clear-cache-dialog";
import { ParallelDownloadsRow } from "@/pages/settings/components/parallel-downloads-row";
import { UsageBreakdown } from "@/pages/settings/components/usage-breakdown";
import { useCache } from "@/pages/settings/hooks/use-cache";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { useStorage } from "@/pages/settings/hooks/use-storage";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Muted } from "@/components/ui/muted";
import {
  SettingAction,
  SettingBlock,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.storage;

interface StorageRowsProps {
  open: boolean;
  busy: boolean;
}

function freedLine(bytes: number): string {
  const size = sizeLabel(bytes);
  return bytes > 0 ? t`${size} freed` : t`Nothing to remove`;
}

function Aside({ bytes }: { bytes: number | null }) {
  return bytes === null ? null : <Muted>{freeable(bytes)}</Muted>;
}

export function StorageRows({ open, busy }: StorageRowsProps) {
  const { form } = useSettings();
  const storage = useStorage(open);
  const cache = useCache(open);
  const [confirmingUnused, setConfirmingUnused] = useState(false);
  const [confirmingLogs, setConfirmingLogs] = useState(false);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [removingUnused, setRemovingUnused] = useState(false);
  const [deletingLogs, setDeletingLogs] = useState(false);
  const unused = storage.usage?.unused ?? null;
  const oldLogs = storage.logs?.old ?? null;

  function removeUnusedFiles() {
    setRemovingUnused(true);
    removeUnused()
      .then((tidied) => {
        showSaved(t`Unused game files removed`, freedLine(tidied.freed));
        storage.unusedGone();
      })
      .catch(showFailure)
      .finally(() => setRemovingUnused(false));
  }

  function deleteOldLogs() {
    setDeletingLogs(true);
    removeOldLogs()
      .then((freed) => {
        showSaved(t`Old logs deleted`, freedLine(freed));
        storage.oldLogsGone();
      })
      .catch(showFailure)
      .finally(() => setDeletingLogs(false));
  }

  function clearCache() {
    cache
      .clear()
      .then(() => {
        showSaved(t`Cache cleared`, webCacheLaterText());
        storage.refresh();
      })
      .catch(showFailure);
  }

  return (
    <>
      <SettingsSection title={i18n._(ROWS.usage.name)}>
        <SettingBlock setting={ROWS.usage}>
          <UsageBreakdown
            instances={storage.instances}
            usage={storage.usage}
            logs={storage.logs}
            failed={storage.failed}
          />
        </SettingBlock>
      </SettingsSection>
      <SettingsSection title={t`Free up space`}>
        <SettingRow setting={ROWS.unused}>
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={unused?.freed ?? null} />
            <BusyButton
              label={t`Remove the unused game files`}
              busy={busy}
              working={removingUnused}
              disabled={!unused || unused.parts.length === 0}
              onClick={() => setConfirmingUnused(true)}
            >
              <Trash2 />
            </BusyButton>
          </div>
        </SettingRow>
        <SettingRow setting={ROWS.oldLogs}>
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={oldLogs} />
            <SettingAction
              label={t`Delete the old logs`}
              disabled={deletingLogs || oldLogs === null || oldLogs === 0}
              onClick={() => setConfirmingLogs(true)}
            >
              <Trash2 />
            </SettingAction>
          </div>
        </SettingRow>
        <SettingRow setting={ROWS.cache} hint={cacheHint(cache.usage)}>
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={cache.usage?.total ?? null} />
            <BusyButton
              label={t`Clear the cache`}
              busy={busy}
              working={cache.clearing}
              disabled={cache.usage?.total === 0}
              onClick={() => setConfirmingClear(true)}
            >
              <Eraser />
            </BusyButton>
          </div>
        </SettingRow>
      </SettingsSection>
      {!form.failed && (
        <SettingsSection>
          <ParallelDownloadsRow />
        </SettingsSection>
      )}
      <ConfirmDialog
        open={confirmingUnused}
        title={t`Remove unused game files?`}
        description={t`No instance uses these. They are downloaded again when needed.`}
        confirmLabel={t({
          message: "Remove",
          comment: "Button: removes the unused game files",
        })}
        tone="destructive"
        onClose={() => setConfirmingUnused(false)}
        onConfirm={removeUnusedFiles}
      >
        {unused && (
          <ul className="flex flex-col gap-1 text-[13px]">
            {unused.parts.map((part) => (
              <li key={part}>{partLabel(part)}</li>
            ))}
          </ul>
        )}
      </ConfirmDialog>
      <ConfirmDialog
        open={confirmingLogs}
        title={t`Delete old logs?`}
        description={t`Earlier launcher logs and archived game logs will be permanently deleted. The latest are kept.`}
        confirmLabel={t({
          message: "Delete",
          comment: "Button: deletes the old logs",
        })}
        tone="destructive"
        onClose={() => setConfirmingLogs(false)}
        onConfirm={deleteOldLogs}
      />
      <ClearCacheDialog
        open={confirmingClear}
        usage={cache.usage}
        onClose={() => setConfirmingClear(false)}
        onClear={clearCache}
      />
    </>
  );
}
