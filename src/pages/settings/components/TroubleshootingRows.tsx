import { useState } from "react";
import { Switch } from "@createrington/ui";
import {
  Check,
  Copy,
  Download,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Share2,
} from "lucide-react";
import { useCopied } from "@/hooks/use-copied";
import { openLogFolder } from "@/lib/logs";
import { SETTINGS } from "@/lib/settingsSearch";
import { showFailure, showSaved } from "@/components/toasts/show";
import {
  getDiagnostics,
  openDataFolder,
  removeJava,
  saveDiagnostics,
  shareLauncherLog,
} from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/BusyButton";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { useShare } from "@/hooks/use-share";
import { LogShareResult } from "@/components/log-share-result";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.troubleshooting;

interface TroubleshootingRowsProps {
  busy: boolean;
}

function CopyDiagnosticsButton() {
  const { copied, flash } = useCopied();

  function copy() {
    getDiagnostics()
      .then((text) => navigator.clipboard.writeText(text))
      .then(() => flash())
      .catch(showFailure);
  }

  return (
    <SettingAction
      label={copied === null ? "Copy the diagnostic info" : "Copied"}
      onClick={copy}
    >
      {copied === null ? <Copy /> : <Check />}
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
    <SettingAction
      label="Save the diagnostic info"
      disabled={saving}
      onClick={save}
    >
      <Download />
    </SettingAction>
  );
}

export function TroubleshootingRows({ busy }: TroubleshootingRowsProps) {
  const { form } = useSettings();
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
          <SettingAction
            label="Open the log folder"
            onClick={() => openLogFolder().catch(showFailure)}
          >
            <FolderOpen />
          </SettingAction>
        </SettingRow>
        <SettingRow setting={ROWS.dataFolder}>
          <SettingAction
            label="Open the data folder"
            onClick={() => openDataFolder().catch(showFailure)}
          >
            <FolderOpen />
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
            label="Share the launcher log"
            loading={share.state.status === "sharing"}
            onClick={share.share}
          >
            <Share2 />
          </SettingAction>
        </SettingRow>
        <LogShareResult state={share.state} />
      </SettingsSection>
      <SettingsSection title="Reset">
        <SettingRow setting={ROWS.reinstallJava}>
          <BusyButton
            label={ROWS.reinstallJava.name}
            busy={busy}
            working={removingJava}
            onClick={reinstallJava}
          >
            <RefreshCw />
          </BusyButton>
        </SettingRow>
        {!form.failed && (
          <SettingRow setting={ROWS.reset}>
            <SettingAction
              label={ROWS.reset.name}
              tone="destructive"
              disabled={resetting || !form.stored}
              onClick={() => setConfirmingReset(true)}
            >
              <RotateCcw />
            </SettingAction>
          </SettingRow>
        )}
      </SettingsSection>
      <ConfirmDialog
        open={confirmingReset}
        title="Reset all settings?"
        description="Every setting goes back to its default. Each instance's own options, your accounts and your CurseForge key stay."
        confirmLabel="Reset"
        tone="destructive"
        onClose={() => setConfirmingReset(false)}
        onConfirm={resetSettings}
      />
    </>
  );
}
