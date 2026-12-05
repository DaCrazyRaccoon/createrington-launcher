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
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useCopied } from "@/hooks/use-copied";
import { openLogFolder } from "@/lib/logs";
import { SETTINGS } from "@/lib/settings-search";
import { showFailure, showSaved } from "@/components/toasts/show";
import {
  getDiagnostics,
  openDataFolder,
  removeJava,
  saveDiagnostics,
  shareLauncherLog,
} from "@/lib/troubleshooting";
import { BusyButton } from "@/pages/settings/components/busy-button";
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
      label={copied === null ? t`Copy the diagnostic info` : t`Copied`}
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
        if (name) showSaved(t`Diagnostic info saved`, name);
      })
      .catch(showFailure)
      .finally(() => setSaving(false));
  }

  return (
    <SettingAction
      label={t`Save the diagnostic info`}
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
          t`Java will be reinstalled`,
          t({
            message: "Downloaded again when an instance needs it",
            comment:
              'Under "Java will be reinstalled": Java is what is downloaded, later',
          }),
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
          t`Settings reset`,
          t`All settings are back to their defaults`,
        ),
      )
      .catch(showFailure)
      .finally(() => setResetting(false));
  }

  return (
    <>
      <SettingsSection title={t`Folders`}>
        <SettingRow setting={ROWS.logFolder}>
          <SettingAction
            label={t`Open the log folder`}
            onClick={() => openLogFolder().catch(showFailure)}
          >
            <FolderOpen />
          </SettingAction>
        </SettingRow>
        <SettingRow setting={ROWS.dataFolder}>
          <SettingAction
            label={t`Open the data folder`}
            onClick={() => openDataFolder().catch(showFailure)}
          >
            <FolderOpen />
          </SettingAction>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={t`Bug report`}>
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
              aria-label={i18n._(ROWS.verboseLogging.name)}
              onCheckedChange={(on) =>
                form.draft.change({ verboseLogging: on })
              }
            />
          </SettingRow>
        )}
        <SettingRow setting={ROWS.launcherLog}>
          <SettingAction
            label={t`Share the launcher log`}
            loading={share.state.status === "sharing"}
            onClick={share.share}
          >
            <Share2 />
          </SettingAction>
        </SettingRow>
        <LogShareResult state={share.state} />
      </SettingsSection>
      <SettingsSection
        title={t({
          message: "Reset",
          context: "section heading",
          comment: "Heading of the section that resets Java or the settings",
        })}
      >
        <SettingRow setting={ROWS.reinstallJava}>
          <BusyButton
            label={i18n._(ROWS.reinstallJava.name)}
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
              label={i18n._(ROWS.reset.name)}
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
        title={t`Reset all settings?`}
        description={t`Restores all defaults. Instance options, accounts and the CurseForge key are kept.`}
        confirmLabel={t({
          message: "Reset",
          comment: "Button: resets all settings",
        })}
        tone="destructive"
        onClose={() => setConfirmingReset(false)}
        onConfirm={resetSettings}
      />
    </>
  );
}
