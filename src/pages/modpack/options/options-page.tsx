import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useState } from "react";
import { Switch } from "@createrington/ui";
import { Copy, FolderOpen, Share2, Trash2, Wrench } from "lucide-react";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { BackupRows } from "@/pages/modpack/options/components/backup-rows";
import { HooksRows } from "@/pages/modpack/options/components/hooks-rows";
import { JvmRows } from "@/pages/modpack/options/components/jvm-rows";
import { OverrideRow } from "@/pages/modpack/options/components/override-row";
import { WindowRows } from "@/pages/modpack/options/components/window-rows";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import { openInstanceFolder } from "@/lib/instances";
import type { Modpack } from "@/lib/modpack";
import { GAME_SETTINGS } from "@/lib/game-settings";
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
  const remove = t`Remove instance`;
  const duplicate = t({
    message: "Duplicate",
    context: "Option name",
    comment: "Option that copies the instance",
  });
  const repair = t({
    message: "Repair",
    context: "Option name",
    comment: "Option that checks the game files and fixes them",
  });
  const modpackName = modpack.name;

  return (
    <div
      className="group/bar relative flex min-h-0 flex-1 flex-col"
      data-bar={draft.changed || draft.saving ? "shown" : "hidden"}
    >
      <section
        aria-label={t`Options`}
        className="bg-card border-border relative min-h-0 flex-1 overflow-y-auto border-t"
      >
        <div className="flex max-w-175 flex-col gap-5 px-6 pt-5 pb-5 group-data-[bar=shown]/bar:pb-22">
          {form.failed ? (
            <ErrorState error={form.error} onRetry={form.retry}>
              {t`Could not load the options.`}
            </ErrorState>
          ) : (
            <SettingsSection title={t`Content`}>
              <SettingRow
                name={t`Content management`}
                hint={t`Add, update, disable and delete content`}
              >
                <Switch
                  checked={values?.contentManagement === true}
                  disabled={!values}
                  aria-label={t`Content management`}
                  onCheckedChange={(on) =>
                    draft.change({ contentManagement: on })
                  }
                />
              </SettingRow>
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title={t`Game`}>
              <OverrideRow
                name={i18n._(MEMORY)}
                hint={t`How much memory this instance may use`}
                own={values.memoryOwn}
                disabled={action.playing}
                onChoose={(own) => form.choose("memory", own)}
              >
                <MemorySlider
                  label={i18n._(MEMORY)}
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
            <SettingsSection title={t`Window`}>
              <WindowRows
                settings={stored.window}
                form={form}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title={t`Backups`}>
              <BackupRows settings={stored.backups} form={form} />
            </SettingsSection>
          )}

          {stored && values && (
            <SettingsSection title={t`Launch hooks`}>
              <HooksRows
                settings={stored.hooks}
                form={form}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          <SettingsSection title={t`Files`}>
            <SettingRow
              name={t`Game folder`}
              hint={t`Worlds, screenshots, resource packs and shaders`}
            >
              <SettingAction
                label={t`Open the game folder`}
                onClick={() => openInstanceFolder(instance).catch(showFailure)}
              >
                <FolderOpen />
              </SettingAction>
            </SettingRow>
            <SettingRow
              name={duplicate}
              hint={t`Creates a copy of this instance`}
            >
              <SettingAction
                label={duplicate}
                disabled={action.busy}
                onClick={() => setDuplicating(true)}
              >
                <Copy />
              </SettingAction>
            </SettingRow>
            <SettingRow
              name={repair}
              hint={t`Checks game files and downloads damaged ones again`}
            >
              <Blocked
                reason={repairBlocked ? t`Another instance is running` : null}
              >
                <SettingAction
                  label={repair}
                  disabled={action.busy}
                  onClick={action.repair}
                >
                  <Wrench />
                </SettingAction>
              </Blocked>
            </SettingRow>
            <SettingRow
              name={t`Game log`}
              hint={t`Uploads the last game log to mclo.gs, where anyone with the link can read it`}
            >
              <SettingAction
                label={t`Share the game log`}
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
              name={remove}
              hint={t`Deletes the instance with its worlds and settings`}
            >
              <SettingAction
                label={remove}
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
        title={t`Remove ${modpackName}?`}
        description={t`The game folder will be permanently deleted, with its mods, worlds, settings, screenshots and maps. Java and Minecraft stay installed.`}
        confirmLabel={t({
          message: "Remove",
          comment: "Button: removes the instance",
        })}
        tone="destructive"
        onClose={() => setConfirmingRemoval(false)}
        onConfirm={action.remove}
      />
    </div>
  );
}
