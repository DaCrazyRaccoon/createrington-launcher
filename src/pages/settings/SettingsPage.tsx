import { useState, type ReactNode } from "react";
import {
  Button,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { Memory } from "@/hooks/use-memory";
import type { LauncherInfo } from "@/lib/launcher";
import { openLogFolder } from "@/lib/logs";
import { CurseforgeKeyRow } from "@/pages/settings/components/CurseforgeKeyRow";
import { DiscordPresenceRow } from "@/pages/settings/components/DiscordPresenceRow";
import { MemorySlider } from "@/components/ui/memory-slider";
import { TitledPage } from "@/components/page-frame";
import { SettingRow } from "@/components/ui/setting-rows";

type SettingsTab = "game" | "launcher";

const TABS: { id: SettingsTab; label: string }[] = [
  { id: "game", label: "Game" },
  { id: "launcher", label: "Launcher" },
];

interface SettingsPageProps {
  info: LauncherInfo | null;
  memory: Memory;
  playing: boolean;
  notice: ReactNode;
}

function TabPanel({ id, children }: { id: SettingsTab; children: ReactNode }) {
  return (
    <TabsContent
      value={id}
      className="bg-card border-border relative min-h-0 overflow-y-auto border-t"
    >
      <div className="flex max-w-175 flex-col gap-5 px-6 py-5">{children}</div>
    </TabsContent>
  );
}

export function SettingsPage({
  info,
  memory,
  playing,
  notice,
}: SettingsPageProps) {
  const [tab, setTab] = useState<SettingsTab>("game");
  const settings = memory.settings;

  return (
    <Tabs
      value={tab}
      className="contents"
      onValueChange={(next) => setTab(next as SettingsTab)}
    >
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Settings</h1>
            <TabsList className="ml-7 h-full gap-5 rounded-none bg-transparent p-0">
              {TABS.map(({ id, label }) => (
                <TabsTrigger
                  key={id}
                  value={id}
                  className="hover:text-foreground data-[state=active]:border-primary h-full rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none"
                >
                  {label}
                </TabsTrigger>
              ))}
            </TabsList>
          </>
        }
        notice={notice}
      >
        <TabPanel id="game">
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
        </TabPanel>
        <TabPanel id="launcher">
          <DiscordPresenceRow />
          <CurseforgeKeyRow />
          <SettingRow name="Launcher log">
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              onClick={() => openLogFolder().catch(() => undefined)}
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
        </TabPanel>
      </TitledPage>
    </Tabs>
  );
}
