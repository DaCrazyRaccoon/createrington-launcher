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
  Label,
  RadioGroup,
  RadioGroupItem,
  Switch,
} from "@createrington/ui";
import { AlertDialogContent } from "@/components/ui/dialog";
import { ArrowRight, FolderOpen, Share2, Trash2, Wrench } from "lucide-react";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { JvmRows } from "@/pages/modpack/options/components/JvmRows";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import { openInstanceFolder } from "@/lib/instances";
import { gigabytes } from "@/lib/memory";
import type { Modpack } from "@/lib/modpack";
import { showFailure } from "@/lib/toasts";
import { LogShareResult } from "@/components/log-share-result";
import { SaveBar } from "@/components/save-bar";
import { Hint } from "@/components/ui/hint";
import { MemorySlider } from "@/components/ui/memory-slider";
import {
  SettingRow,
  SettingsSection,
  SettingText,
} from "@/components/ui/setting-rows";

interface OptionsPageProps {
  instance: string;
  modpack: Modpack;
  action: MainAction;
  form: OptionsForm;
  launcherMb: number | null;
  share: LogShare;
  gameElsewhere: boolean;
  onOpenSettings: () => void;
}

const PLAYING_HINT = "Another modpack is being played";

export function OptionsPage({
  instance,
  modpack,
  action,
  form,
  launcherMb: launcherSetting,
  share,
  gameElsewhere,
  onOpenSettings,
}: OptionsPageProps) {
  const repairBlocked = gameElsewhere && !action.busy;
  const { stored, draft } = form;
  const launcherMb = launcherSetting ?? stored?.memory.launcherMb ?? 0;
  const values = draft.values;
  const sharing = share.state.status === "sharing";
  const [confirmingRemoval, setConfirmingRemoval] = useState(false);
  const chooseCustom = (customMb: number) => draft.change({ customMb });

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <section
        aria-label="Options"
        className="bg-card border-border relative min-h-0 flex-1 overflow-y-auto border-t"
      >
        <div className="flex max-w-175 flex-col gap-5 px-6 pt-5 pb-22">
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

          {stored && values && (
            <SettingsSection title="Game">
              <SettingText
                name="Memory allocation"
                hint="How much memory Minecraft may use in this modpack"
              />
              <RadioGroup
                aria-label="Memory allocation"
                className="flex flex-col gap-0.5"
                value={values.customMb === null ? "launcher" : "custom"}
                disabled={action.playing}
                onValueChange={(value) =>
                  draft.change({
                    customMb: value === "custom" ? launcherMb : null,
                  })
                }
              >
                <div className="flex min-h-9 items-center gap-2.5">
                  <RadioGroupItem id="memory-launcher" value="launcher" />
                  <Label
                    htmlFor="memory-launcher"
                    className="gap-2.5 font-normal"
                  >
                    Createrington settings
                    <span className="text-muted-foreground tabular-nums">
                      {gigabytes(launcherMb)}
                    </span>
                  </Label>
                  <button
                    type="button"
                    className="text-muted-foreground hover:text-foreground ml-auto flex items-center gap-1 rounded-sm text-[12.5px] [&_svg]:size-3.5"
                    onClick={onOpenSettings}
                  >
                    Change in Settings
                    <ArrowRight />
                  </button>
                </div>
                <div className="flex min-h-9 items-center gap-2.5">
                  <RadioGroupItem id="memory-custom" value="custom" />
                  <Label htmlFor="memory-custom" className="font-normal">
                    Custom RAM allocation
                  </Label>
                  <MemorySlider
                    label="Custom RAM allocation"
                    className="ml-auto"
                    memoryMb={values.customMb ?? launcherMb}
                    range={stored.memory}
                    disabled={values.customMb === null || action.playing}
                    onMove={chooseCustom}
                    onChoose={chooseCustom}
                  />
                </div>
              </RadioGroup>
              <JvmRows
                settings={stored.jvm}
                draft={draft}
                disabled={action.playing}
              />
            </SettingsSection>
          )}

          <SettingsSection title="Files">
            <SettingRow
              name="Game folder"
              hint="Worlds, screenshots, resource packs and shaders"
            >
              <Button
                variant="outline"
                size="sm"
                className="mb-1"
                onClick={() => openInstanceFolder(instance).catch(showFailure)}
              >
                <FolderOpen />
                Open folder
              </Button>
            </SettingRow>
            <SettingRow
              name="Repair"
              hint="Checks every game file and downloads the damaged ones again"
            >
              <Hint text={PLAYING_HINT} side="top" when={() => repairBlocked}>
                <Button
                  variant="outline"
                  size="sm"
                  className="mb-1 aria-disabled:opacity-50"
                  disabled={action.busy}
                  aria-disabled={repairBlocked || undefined}
                  onClick={repairBlocked ? undefined : action.repair}
                >
                  <Wrench />
                  Repair
                </Button>
              </Hint>
            </SettingRow>
            <SettingRow
              name="Game log"
              hint="Uploads the log of your last game to mclo.gs, where anyone with the link can read it"
            >
              <Button
                variant="outline"
                size="sm"
                className="mb-1"
                disabled={sharing}
                onClick={share.share}
              >
                <Share2 />
                {sharing ? "Sharing" : "Share log"}
              </Button>
            </SettingRow>
            <LogShareResult state={share.state} />
          </SettingsSection>

          <SettingsSection title="Remove">
            <SettingRow
              name="Remove"
              hint="Deletes the modpack with your worlds and settings"
            >
              <Button
                variant="outline"
                tone="destructive"
                size="sm"
                className="mb-1"
                disabled={action.busy}
                onClick={() => setConfirmingRemoval(true)}
              >
                <Trash2 />
                Remove
              </Button>
            </SettingRow>
          </SettingsSection>
        </div>
      </section>
      <SaveBar
        draft={draft}
        fade="from-card"
        className="left-6 w-[min(calc(100%-3rem),40.75rem)]"
      />

      <AlertDialog open={confirmingRemoval} onOpenChange={setConfirmingRemoval}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Remove {modpack.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              This deletes the game folder of the modpack for good: its mods,
              your worlds, settings, screenshots and maps. Java and Minecraft
              stay installed.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction tone="destructive" onClick={action.remove}>
              Remove
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
