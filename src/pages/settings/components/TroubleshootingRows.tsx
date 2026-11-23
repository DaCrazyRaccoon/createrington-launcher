import { useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Switch,
} from "@createrington/ui";
import {
  Check,
  Copy,
  Download,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Share2,
} from "lucide-react";
import { openLogFolder } from "@/lib/logs";
import { SETTINGS } from "@/lib/settingsSearch";
import { showFailure, showSaved } from "@/lib/toasts";
import {
  getDiagnostics,
  openDataFolder,
  removeJava,
  saveDiagnostics,
  shareLauncherLog,
} from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/BusyButton";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { useShare } from "@/hooks/use-share";
import { LogShareResult } from "@/components/log-share-result";
import { AlertDialogContent } from "@/components/ui/dialog";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.troubleshooting;

const COPIED_FOR_MS = 2000;

interface TroubleshootingRowsProps {
  form: SettingsForm;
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
    <SettingAction onClick={copy}>
      {copied ? <Check /> : <Copy />}
      {copied ? "Copied" : "Copy"}
    </SettingAction>
  );
}

function SaveDiagnosticsButton() {
  const [saving, setSaving] = useState(false);

  function save() {
    setSaving(true);
    saveDiagnostics()
      .then((name) => {
        if (name) showSaved("Diagnostic info saved", name);
      })
      .catch(showFailure)
      .finally(() => setSaving(false));
  }

  return (
    <SettingAction disabled={saving} onClick={save}>
      <Download />
      Save
    </SettingAction>
  );
}

export function TroubleshootingRows({ form, busy }: TroubleshootingRowsProps) {
  const share = useShare(shareLauncherLog);
  const [confirmingReset, setConfirmingReset] = useState(false);
  const [removingJava, setRemovingJava] = useState(false);
  const [resetting, setResetting] = useState(false);

  function reinstallJava() {
    setRemovingJava(true);
    removeJava()
      .then(() =>
        showSaved(
          "Java will be reinstalled",
          "It is downloaded again the next time an instance starts or installs",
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
          <SettingAction onClick={() => openLogFolder().catch(showFailure)}>
            <FolderOpen />
            Open
          </SettingAction>
        </SettingRow>
        <SettingRow setting={ROWS.dataFolder}>
          <SettingAction onClick={() => openDataFolder().catch(showFailure)}>
            <FolderOpen />
            Open
          </SettingAction>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Bug report">
        <SettingRow setting={ROWS.diagnostics}>
          <div className="flex shrink-0 gap-2">
            <CopyDiagnosticsButton />
            <SaveDiagnosticsButton />
          </div>
        </SettingRow>
        {!form.failed && (
          <SettingRow setting={ROWS.verboseLogging}>
            <Switch
              checked={form.draft.values?.verboseLogging ?? false}
              disabled={!form.draft.values}
              aria-label={ROWS.verboseLogging.name}
              onCheckedChange={(on) =>
                form.draft.change({ verboseLogging: on })
              }
            />
          </SettingRow>
        )}
        <SettingRow setting={ROWS.launcherLog}>
          <SettingAction
            disabled={share.state.status === "sharing"}
            onClick={share.share}
          >
            <Share2 />
            {share.state.status === "sharing" ? "Sharing" : "Share"}
          </SettingAction>
        </SettingRow>
        <LogShareResult state={share.state} />
      </SettingsSection>
      <SettingsSection title="Reset">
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
        {!form.failed && (
          <SettingRow setting={ROWS.reset}>
            <SettingAction
              tone="destructive"
              disabled={resetting || !form.stored}
              onClick={() => setConfirmingReset(true)}
            >
              <RotateCcw />
              Reset
            </SettingAction>
          </SettingRow>
        )}
      </SettingsSection>
      <AlertDialog open={confirmingReset} onOpenChange={setConfirmingReset}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Reset all settings?</AlertDialogTitle>
            <AlertDialogDescription>
              Every setting goes back to its default. Each instance's own
              options, your accounts and your CurseForge key stay.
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
