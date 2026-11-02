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
  Blocks,
  Download,
  FolderOpen,
  Gamepad2,
  Info,
  type LucideIcon,
} from "lucide-react";
import type { Memory } from "@/hooks/use-memory";
import type { LauncherInfo } from "@/lib/launcher";
import { openLogFolder } from "@/lib/logs";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { showFailure } from "@/lib/toasts";
import { CurseforgeKeyRow } from "@/pages/settings/components/CurseforgeKeyRow";
import { DiscordPresenceRow } from "@/pages/settings/components/DiscordPresenceRow";
import { ParallelDownloadsRow } from "@/pages/settings/components/ParallelDownloadsRow";
import { DialogContent } from "@/components/ui/dialog";
import { MemorySlider } from "@/components/ui/memory-slider";
import { SettingRow } from "@/components/ui/setting-rows";
import { SideTab, SideTabsList } from "@/components/ui/tabs";

export type SettingsSection = "game" | "downloads" | "integrations" | "about";

const SECTIONS: { id: SettingsSection; label: string; icon: LucideIcon }[] = [
  { id: "game", label: "Game", icon: Gamepad2 },
  { id: "downloads", label: "Downloads", icon: Download },
  { id: "integrations", label: "Integrations", icon: Blocks },
  { id: "about", label: "About", icon: Info },
];

interface SettingsDialogProps {
  open: boolean;
  section: SettingsSection;
  info: LauncherInfo | null;
  memory: Memory;
  playing: boolean;
  onSectionChange: (section: SettingsSection) => void;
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
      <div className="flex flex-col gap-5 px-7 pt-5 pb-6">
        <h2 className="flex h-8 items-center text-base font-semibold">
          {label}
        </h2>
        {children}
      </div>
    </TabsContent>
  );
}

export function SettingsDialog({
  open,
  section,
  info,
  memory,
  playing,
  onSectionChange,
  onClose,
}: SettingsDialogProps) {
  const settings = memory.settings;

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
            <SideTabsList>
              {SECTIONS.map(({ id, label, icon: Icon }) => (
                <SideTab key={id} value={id}>
                  <Icon />
                  {label}
                </SideTab>
              ))}
            </SideTabsList>
          </div>
          <div className="flex min-w-0 flex-1 flex-col">
            <Section id="game">
              {settings && (
                <SettingRow
                  name="Memory allocation"
                  hint="How much memory Minecraft may use"
                >
                  <MemorySlider
                    label="Memory allocation"
                    memoryMb={settings.launcherMb}
                    range={settings}
                    disabled={playing}
                    onMove={memory.moveLauncher}
                    onChoose={memory.chooseLauncher}
                  />
                </SettingRow>
              )}
            </Section>
            <Section id="downloads">
              <ParallelDownloadsRow />
            </Section>
            <Section id="integrations">
              <DiscordPresenceRow />
              <CurseforgeKeyRow />
            </Section>
            <Section id="about">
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
              <p className="text-muted-foreground text-xs">
                {info
                  ? `v${info.version} · ${info.channel} · ${info.apiBaseUrl}`
                  : "Not running inside the launcher shell"}
              </p>
            </Section>
          </div>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
