import type { ReactNode } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogTitle,
  Tabs,
  TabsContent,
} from "@createrington/ui";
import {
  AppWindow,
  FolderOpen,
  Gamepad2,
  Palette,
  Plug,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react";
import icon from "../../../src-tauri/icons/icon.png";
import { channelName, type LauncherInfo } from "@/lib/launcher";
import { openLogFolder } from "@/lib/logs";
import { gigabytes } from "@/lib/memory";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { showFailure } from "@/lib/toasts";
import { AppearanceRows } from "@/pages/settings/components/AppearanceRows";
import { IntegrationsRows } from "@/pages/settings/components/IntegrationsRows";
import { OwnValues } from "@/pages/settings/components/OwnValues";
import { ParallelDownloadsRow } from "@/pages/settings/components/ParallelDownloadsRow";
import { PreferencesRows } from "@/pages/settings/components/PreferencesRows";
import { useOverrides } from "@/pages/settings/hooks/use-overrides";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SaveBar } from "@/components/save-bar";
import { DialogContent } from "@/components/ui/dialog";
import { MemorySlider } from "@/components/ui/memory-slider";
import { SettingRow, SettingText } from "@/components/ui/setting-rows";
import { SideTab, SideTabsList } from "@/components/ui/tabs";

export type SettingsSection =
  "game" | "launcher" | "appearance" | "preferences" | "integrations";

const SECTIONS: { id: SettingsSection; label: string; icon: LucideIcon }[] = [
  { id: "game", label: "Game", icon: Gamepad2 },
  { id: "launcher", label: "Launcher", icon: AppWindow },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "preferences", label: "Preferences", icon: SlidersHorizontal },
  { id: "integrations", label: "Integrations", icon: Plug },
];

interface SettingsDialogProps {
  open: boolean;
  section: SettingsSection;
  info: LauncherInfo | null;
  form: SettingsForm;
  playing: boolean;
  onSectionChange: (section: SettingsSection) => void;
  onOpenOptions: (instance: string) => void;
  onClose: () => void;
}

function Section({
  id,
  children,
}: {
  id: SettingsSection;
  children: ReactNode;
}) {
  const label = SECTIONS.find((section) => section.id === id)?.label;

  return (
    <TabsContent value={id} className="min-h-0 overflow-y-auto" tabIndex={-1}>
      <div className="flex flex-col gap-5 px-7 pt-5 pb-22">
        <h2 className="flex h-8 items-center text-base font-semibold">
          {label}
        </h2>
        {children}
      </div>
    </TabsContent>
  );
}

function AboutFooter({ info }: { info: LauncherInfo }) {
  const release =
    info.channel === "production"
      ? `v${info.version}`
      : `v${info.version} · ${channelName(info.channel)}`;

  return (
    <div className="relative -mx-2 -mt-3 -mb-2 flex shrink-0 items-center gap-2 px-3.5 py-3.5">
      <div className="from-sidebar pointer-events-none absolute inset-x-0 bottom-full h-8 bg-linear-to-t to-transparent" />
      <img src={icon} alt="" draggable={false} className="size-6 shrink-0" />
      <div className="min-w-0 text-xs leading-snug break-words">
        <p className="font-medium">Createrington Launcher</p>
        <p className="text-muted-foreground tabular-nums">{release}</p>
      </div>
    </div>
  );
}

export function SettingsDialog({
  open,
  section,
  info,
  form,
  playing,
  onSectionChange,
  onOpenOptions,
  onClose,
}: SettingsDialogProps) {
  const { stored, draft } = form;
  const overrides = useOverrides(open);
  const chooseMemory = (memoryMb: number) => draft.change({ memoryMb });

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent
        size="large"
        className="overflow-hidden text-sm"
        onInteractOutside={keepOpenOnTitleBar}
        onOpenAutoFocus={(event) => event.preventDefault()}
      >
        <Tabs
          value={section}
          orientation="vertical"
          className="flex min-h-0 flex-1 flex-row gap-0"
          onValueChange={(next) => onSectionChange(next as SettingsSection)}
        >
          <div className="bg-sidebar border-border flex w-52 shrink-0 flex-col gap-3 border-r p-2">
            <div className="flex h-12 items-center px-2.5">
              <DialogTitle className="text-base">Settings</DialogTitle>
              <DialogDescription className="sr-only">
                Settings of the launcher
              </DialogDescription>
            </div>
            <div className="-mx-2 min-h-0 flex-1 overflow-y-auto px-2 pb-2">
              <SideTabsList>
                {SECTIONS.map(({ id, label, icon: Icon }) => (
                  <SideTab key={id} value={id}>
                    <Icon />
                    {label}
                  </SideTab>
                ))}
              </SideTabsList>
            </div>
            {info && <AboutFooter info={info} />}
          </div>
          <div className="relative flex min-w-0 flex-1 flex-col">
            <Section id="game">
              {stored && draft.values && (
                <div className="flex min-h-9 items-center justify-between gap-4">
                  <div>
                    <SettingText
                      name="Memory allocation"
                      hint="How much memory Minecraft may use"
                    />
                    <OwnValues
                      name="Memory allocation"
                      owners={
                        overrides?.memory.map(({ instance, memoryMb }) => ({
                          instance,
                          value: gigabytes(memoryMb),
                        })) ?? null
                      }
                      onOpen={onOpenOptions}
                    />
                  </div>
                  <MemorySlider
                    label="Memory allocation"
                    memoryMb={draft.values.memoryMb}
                    range={stored.memory}
                    disabled={playing}
                    onMove={chooseMemory}
                    onChoose={chooseMemory}
                  />
                </div>
              )}
            </Section>
            <Section id="launcher">
              <ParallelDownloadsRow form={form} />
              <SettingRow name="Launcher log">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => openLogFolder().catch(showFailure)}
                >
                  <FolderOpen />
                  Open log folder
                </Button>
              </SettingRow>
            </Section>
            <Section id="appearance">
              <AppearanceRows form={form} />
            </Section>
            <Section id="preferences">
              <PreferencesRows form={form} />
            </Section>
            <Section id="integrations">
              <IntegrationsRows form={form} />
            </Section>
            <SaveBar
              draft={draft}
              fade="from-background"
              className="inset-x-7"
            />
          </div>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
