import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
} from "@createrington/ui";
import { Eraser, Trash2 } from "lucide-react";
import { sizeLabel } from "@/lib/saves";
import {
  freeable,
  partLabel,
  removeOldLogs,
  removeUnused,
} from "@/lib/storage";
import { showFailure, showSaved } from "@/lib/toasts";
import { cacheHint, WEBVIEW_LATER } from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/BusyButton";
import { ClearCacheDialog } from "@/pages/settings/components/ClearCacheDialog";
import { ParallelDownloadsRow } from "@/pages/settings/components/ParallelDownloadsRow";
import { UsageBreakdown } from "@/pages/settings/components/UsageBreakdown";
import { useCache } from "@/pages/settings/hooks/use-cache";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { useStorage } from "@/pages/settings/hooks/use-storage";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

interface StorageRowsProps {
  form: SettingsForm;
  open: boolean;
  busy: boolean;
}

function freedLine(bytes: number): string {
  return bytes > 0 ? `${sizeLabel(bytes)} freed` : "Nothing was left to remove";
}

function Aside({ bytes }: { bytes: number | null }) {
  return bytes === null ? null : <Muted>{freeable(bytes)}</Muted>;
}

export function StorageRows({ form, open, busy }: StorageRowsProps) {
  const storage = useStorage(open);
  const cache = useCache(open);
  const [confirmingUnused, setConfirmingUnused] = useState(false);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [removingUnused, setRemovingUnused] = useState(false);
  const [deletingLogs, setDeletingLogs] = useState(false);
  const unused = storage.usage?.unused ?? null;
  const oldLogs = storage.logs?.old ?? null;

  function removeUnusedFiles() {
    setRemovingUnused(true);
    removeUnused()
      .then((tidied) => {
        showSaved("Unused game files removed", freedLine(tidied.freed));
        storage.unusedGone();
      })
      .catch(showFailure)
      .finally(() => setRemovingUnused(false));
  }

  function deleteOldLogs() {
    setDeletingLogs(true);
    removeOldLogs()
      .then((freed) => {
        showSaved("Old logs deleted", freedLine(freed));
        storage.oldLogsGone();
      })
      .catch(showFailure)
      .finally(() => setDeletingLogs(false));
  }

  function clearCache() {
    cache
      .clear()
      .then(() => {
        showSaved("Cache cleared", `The web cache ${WEBVIEW_LATER}`);
        storage.refresh();
      })
      .catch(showFailure);
  }

  return (
    <>
      <SettingsSection title="Usage">
        <UsageBreakdown
          instances={storage.instances}
          usage={storage.usage}
          logs={storage.logs}
          failed={storage.failed}
        />
      </SettingsSection>
      <SettingsSection title="Downloads">
        <ParallelDownloadsRow form={form} />
      </SettingsSection>
      <SettingsSection title="Free up space">
        <SettingRow
          name="Unused game files"
          hint="Minecraft versions, mod loaders and Java runtimes no modpack runs on anymore. A modpack that needs one again downloads it"
        >
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={unused?.freed ?? null} />
            <BusyButton
              busy={busy}
              working={removingUnused}
              disabled={!unused || unused.parts.length === 0}
              onClick={() => setConfirmingUnused(true)}
            >
              <Trash2 />
              Remove
            </BusyButton>
          </div>
        </SettingRow>
        <SettingRow
          name="Old logs"
          hint="The launcher's earlier logs and the game's archived logs inside each modpack's folder. The latest ones stay"
        >
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={oldLogs} />
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={deletingLogs || oldLogs === null || oldLogs === 0}
              onClick={deleteOldLogs}
            >
              <Trash2 />
              Delete
            </Button>
          </div>
        </SettingRow>
        <SettingRow name="Cache" hint={cacheHint(cache.usage)}>
          <div className="flex shrink-0 items-center gap-3">
            <Aside bytes={cache.usage?.total ?? null} />
            <BusyButton
              busy={busy}
              working={cache.clearing}
              disabled={cache.usage?.total === 0}
              onClick={() => setConfirmingClear(true)}
            >
              <Eraser />
              Clear
            </BusyButton>
          </div>
        </SettingRow>
      </SettingsSection>
      <AlertDialog open={confirmingUnused} onOpenChange={setConfirmingUnused}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Remove unused game files?</AlertDialogTitle>
            <AlertDialogDescription>
              No modpack runs on these anymore. A modpack that needs one again
              downloads it.
            </AlertDialogDescription>
          </AlertDialogHeader>
          {unused && (
            <ul className="flex flex-col gap-1 text-[13px]">
              {unused.parts.map((part) => (
                <li key={part}>{partLabel(part)}</li>
              ))}
            </ul>
          )}
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction onClick={removeUnusedFiles}>
              Remove
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <ClearCacheDialog
        open={confirmingClear}
        usage={cache.usage}
        onOpenChange={setConfirmingClear}
        onClear={clearCache}
      />
    </>
  );
}
