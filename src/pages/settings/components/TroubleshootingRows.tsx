import { useEffect, useRef, useState } from "react";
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
import {
  Check,
  Copy,
  Eraser,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Share2,
} from "lucide-react";
import { formatSize } from "@/lib/contents";
import { openLogFolder } from "@/lib/logs";
import { SETTINGS } from "@/lib/settingsSearch";
import { showFailure, showSaved } from "@/lib/toasts";
import {
  cacheHint,
  getDiagnostics,
  openDataFolder,
  removeJava,
  shareLauncherLog,
  WEBVIEW_LATER,
} from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/BusyButton";
import { ClearCacheDialog } from "@/pages/settings/components/ClearCacheDialog";
import { useCache } from "@/pages/settings/hooks/use-cache";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { useShare } from "@/hooks/use-share";
import { LogShareResult } from "@/components/log-share-result";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.troubleshooting;

const COPIED_FOR_MS = 2000;

interface TroubleshootingRowsProps {
  form: SettingsForm;
  open: boolean;
  busy: boolean;
}

function CopyDiagnosticsButton() {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => () => clearTimeout(timer.current), []);

  function copy() {
    getDiagnostics()
      .then((text) => navigator.clipboard.writeText(text))
      .then(() => {
        setCopied(true);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(false), COPIED_FOR_MS);
      })
      .catch(showFailure);
  }

  return (
    <Button variant="outline" size="sm" className="mb-1" onClick={copy}>
      {copied ? <Check /> : <Copy />}
      {copied ? "Copied" : "Copy"}
    </Button>
  );
}

export function TroubleshootingRows({
  form,
  open,
  busy,
}: TroubleshootingRowsProps) {
  const cache = useCache(open);
  const share = useShare(shareLauncherLog);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [confirmingReset, setConfirmingReset] = useState(false);
  const [removingJava, setRemovingJava] = useState(false);
  const [resetting, setResetting] = useState(false);
  const usage = cache.usage;

  function clearCache() {
    cache
      .clear()
      .then(() => showSaved("Cache cleared", `The web cache ${WEBVIEW_LATER}`))
      .catch(showFailure);
  }

  function reinstallJava() {
    setRemovingJava(true);
    removeJava()
      .then(() =>
        showSaved(
          "Java removed",
          "It is downloaded again the next time a modpack starts or installs",
        ),
      )
      .catch(showFailure)
      .finally(() => setRemovingJava(false));
  }

  function resetSettings() {
    setResetting(true);
    form
      .reset()
      .then(() =>
        showSaved(
          "Settings reset",
          "Every launcher setting is back to its default",
        ),
      )
      .catch(showFailure)
      .finally(() => setResetting(false));
  }

  return (
    <>
      <SettingsSection title="Folders">
        <SettingRow setting={ROWS.logFolder}>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={() => openLogFolder().catch(showFailure)}
          >
            <FolderOpen />
            Open
          </Button>
        </SettingRow>
        <SettingRow setting={ROWS.dataFolder}>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={() => openDataFolder().catch(showFailure)}
          >
            <FolderOpen />
            Open
          </Button>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Cache">
        <SettingRow setting={ROWS.clearCache} hint={cacheHint(usage)}>
          <div className="flex shrink-0 items-center gap-3">
            {usage && <Muted>{formatSize(usage.total)}</Muted>}
            <BusyButton
              busy={busy}
              working={cache.clearing}
              onClick={() => setConfirmingClear(true)}
            >
              <Eraser />
              Clear
            </BusyButton>
          </div>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Bug report">
        <SettingRow setting={ROWS.diagnostics}>
          <CopyDiagnosticsButton />
        </SettingRow>
        <SettingRow setting={ROWS.launcherLog}>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            disabled={share.state.status === "sharing"}
            onClick={share.share}
          >
            <Share2 />
            {share.state.status === "sharing" ? "Sharing" : "Share"}
          </Button>
        </SettingRow>
        <LogShareResult state={share.state} />
      </SettingsSection>
      <SettingsSection title="Java">
        <SettingRow setting={ROWS.reinstallJava}>
          <BusyButton
            busy={busy}
            working={removingJava}
            onClick={reinstallJava}
          >
            <RefreshCw />
            Reinstall
          </BusyButton>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Reset">
        <SettingRow setting={ROWS.reset}>
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            className="mb-1"
            disabled={resetting || !form.stored}
            onClick={() => setConfirmingReset(true)}
          >
            <RotateCcw />
            Reset
          </Button>
        </SettingRow>
      </SettingsSection>
      <ClearCacheDialog
        open={confirmingClear}
        usage={usage}
        onOpenChange={setConfirmingClear}
        onClear={clearCache}
      />
      <AlertDialog open={confirmingReset} onOpenChange={setConfirmingReset}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Reset all settings?</AlertDialogTitle>
            <AlertDialogDescription>
              Every setting goes back to its default. A modpack's own options
              and your credentials stay.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction tone="destructive" onClick={resetSettings}>
              Reset
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
