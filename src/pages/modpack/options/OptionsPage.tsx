import { useState } from "react";
import { Switch } from "@createrington/ui";
import { Copy, FolderOpen, Share2, Trash2, Wrench } from "lucide-react";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { BackupRows } from "@/pages/modpack/options/components/BackupRows";
import { HooksRows } from "@/pages/modpack/options/components/HooksRows";
import { JvmRows } from "@/pages/modpack/options/components/JvmRows";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import { WindowRows } from "@/pages/modpack/options/components/WindowRows";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import { openInstanceFolder } from "@/lib/instances";
import type { Modpack } from "@/lib/modpack";
import { GAME_SETTINGS } from "@/lib/gameSettings";
import { showFailure } from "@/components/toasts/show";
import { DuplicateInstanceDialog } from "@/components/duplicate-instance-dialog";
import { LogShareResult } from "@/components/log-share-result";
import { SaveBar } from "@/components/save-bar";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { ErrorState } from "@/components/ui/empty-state";
import { Blocked } from "@/components/ui/blocked";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";

interface OptionsPageProps {
  instance: string;
  modpack: Modpack;
  action: MainAction;
  form: OptionsForm;
  launcherMb: number | null;
  share: LogShare;
  gameElsewhere: boolean;
}

const MEMORY = GAME_SETTINGS.memory.name;
const REMOVE = "Remove instance";
const PLAYING_HINT = "Another instance is being played";
const UNREAD = "The options of this instance could not be read.";

export function OptionsPage({
  instance,
  modpack,
  action,
  form,
  launcherMb: launcherSetting,
  share,
  gameElsewhere,
}: OptionsPageProps) {
  const repairBlocked = gameElsewhere && !action.busy;
  const { stored, draft } = form;
  const launcherMb = launcherSetting ?? stored?.memory.launcherMb ?? 0;
  const values = draft.values;
  const [confirmingRemoval, setConfirmingRemoval] = useState(false);
  const [duplicating, setDuplicating] = useState(false);
  const chooseCustom = (customMb: number) => draft.change({ customMb });

  return (
    <div
      className="group/bar relative flex min-h-0 flex-1 flex-col"
      data-bar={draft.changed || draft.saving ? "shown" : "hidden"}
    >
      <section
        aria-label="Options"
        className="bg-card border-border relative min-h-0 flex-1 overflow-y-auto border-t"
      >
        <div className="flex max-w-175 flex-col gap-5 px-6 pt-5 pb-5 group-data-[bar=shown]/bar:pb-22">
          {form.failed ? (
            <ErrorState error={form.error} onRetry={form.retry}>
              {UNREAD}
            </ErrorState>
          ) : (
            <SettingsSection title="Contents">
              <SettingRow
                name="Content management"
                hint="Add, update, switch off and delete content"
              >
                <Switch
                  checked={values?.contentManagement === true}
                  disabled={!values}
                  aria-label="Content management"
                  onCheckedChange={(on) =>
                    draft.change({ contentManagement: on })
                  }
                />
              </SettingRow>
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title="Game">
              <OverrideRow
                name={MEMORY}
                hint="How much memory Minecraft may use in this instance"
                own={values.memoryOwn}
                disabled={action.playing}
                onChoose={(own) => form.choose("memory", own)}
              >
                <MemorySlider
                  label={MEMORY}
                  memoryMb={values.memoryOwn ? values.customMb : launcherMb}
                  range={stored.memory}
                  disabled={!values.memoryOwn || action.playing}
                  onMove={chooseCustom}
                  onChoose={chooseCustom}
                />
              </OverrideRow>
              <JvmRows
                settings={stored.jvm}
                form={form}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title="Window">
              <WindowRows
                settings={stored.window}
                form={form}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title="Backups">
              <BackupRows settings={stored.backups} form={form} />
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title="Launch hooks">
              <HooksRows
                settings={stored.hooks}
                form={form}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          <SettingsSection title="Files">
            <SettingRow
              name="Game folder"
              hint="Worlds, screenshots, resource packs and shaders"
            >
              <SettingAction
                label="Open the game folder"
                onClick={() => openInstanceFolder(instance).catch(showFailure)}
              >
                <FolderOpen />
              </SettingAction>
            </SettingRow>
            <SettingRow
              name="Duplicate"
              hint="Makes a second instance with everything this one holds"
            >
              <SettingAction
                label="Duplicate"
                disabled={action.busy}
                onClick={() => setDuplicating(true)}
              >
                <Copy />
              </SettingAction>
            </SettingRow>
            <SettingRow
              name="Repair"
              hint="Checks every game file and downloads the damaged ones again"
            >
              <Blocked reason={repairBlocked ? PLAYING_HINT : null}>
                <SettingAction
                  label="Repair"
                  disabled={action.busy}
                  onClick={action.repair}
                >
                  <Wrench />
                </SettingAction>
              </Blocked>
            </SettingRow>
            <SettingRow
              name="Game log"
              hint="Uploads the log of your last game to mclo.gs, where anyone with the link can read it"
            >
              <SettingAction
                label="Share the game log"
                loading={share.state.status === "sharing"}
                onClick={share.share}
              >
                <Share2 />
              </SettingAction>
            </SettingRow>
            <LogShareResult state={share.state} />
          </SettingsSection>

          <SettingsSection>
            <SettingRow
              name={REMOVE}
              hint="Deletes the instance with your worlds and settings"
            >
              <SettingAction
                label={REMOVE}
                tone="destructive"
                disabled={action.busy}
                onClick={() => setConfirmingRemoval(true)}
              >
                <Trash2 />
              </SettingAction>
            </SettingRow>
          </SettingsSection>
        </div>
      </section>
      <SaveBar
        draft={draft}
        fade="from-card"
        className="left-6 w-[min(calc(100%-3rem),40.75rem)]"
      />

      <DuplicateInstanceDialog
        instance={duplicating ? { id: instance, name: modpack.name } : null}
        onClose={() => setDuplicating(false)}
      />
      <ConfirmDialog
        open={confirmingRemoval}
        title={`Remove ${modpack.name}?`}
        description="This deletes the game folder of the instance for good: its mods, your worlds, settings, screenshots and maps. Java and Minecraft stay installed."
        confirmLabel="Remove"
        tone="destructive"
        onClose={() => setConfirmingRemoval(false)}
        onConfirm={action.remove}
      />
    </div>
  );
}
