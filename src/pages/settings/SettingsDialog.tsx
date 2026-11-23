import { useRef, type ReactNode } from "react";
import {
  Dialog,
  DialogDescription,
  DialogTitle,
  Tabs,
  TabsContent,
} from "@createrington/ui";
import {
  Bell,
  Gamepad2,
  Hammer,
  HardDrive,
  Info,
  Package,
  Palette,
  Plug,
  SlidersHorizontal,
  Terminal,
  UserRound,
} from "lucide-react";
import icon from "../../../src-tauri/icons/icon.png";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import { channelName, type LauncherInfo } from "@/lib/launcher";
import type { SettingsSection } from "@/lib/settingsSearch";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { AccountRows } from "@/pages/settings/components/AccountRows";
import { AppearanceRows } from "@/pages/settings/components/AppearanceRows";
import { ContentRows } from "@/pages/settings/components/ContentRows";
import { GameRows } from "@/pages/settings/components/GameRows";
import { HooksRows } from "@/pages/settings/components/HooksRows";
import { IntegrationsRows } from "@/pages/settings/components/IntegrationsRows";
import { NotificationsRows } from "@/pages/settings/components/NotificationsRows";
import { PreferencesRows } from "@/pages/settings/components/PreferencesRows";
import {
  SettingsNav,
  type NavSection,
} from "@/pages/settings/components/SettingsNav";
import { StorageRows } from "@/pages/settings/components/StorageRows";
import { TroubleshootingRows } from "@/pages/settings/components/TroubleshootingRows";
import { ScrollFade } from "@/pages/settings/components/ScrollFade";
import { useFoundSetting } from "@/pages/settings/hooks/use-found-setting";
import { useOverrides } from "@/pages/settings/hooks/use-overrides";
import { useScrollEdges } from "@/pages/settings/hooks/use-scroll-edges";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SaveBar } from "@/components/save-bar";
import { CloseButton } from "@/components/ui/close-button";
import { DialogContent } from "@/components/ui/dialog";
import { ErrorState } from "@/components/ui/empty-state";
import { Note } from "@/components/ui/note";

const INSTANCES = "Instances";
const LAUNCHER = "Launcher";
const MAINTENANCE = "Maintenance";
const GAME_PLAYING =
  "Settings that apply when the game starts can change once it closes";
const HOOKS_PLAYING = "Launch hooks can change once the game closes";
const UNREAD = "The settings could not be read.";

const SECTIONS: NavSection[] = [
  { id: "account", label: "Account", icon: UserRound },
  { id: "game", label: "Minecraft", icon: Gamepad2, group: INSTANCES },
  { id: "hooks", label: "Launch hooks", icon: Terminal, group: INSTANCES },
  { id: "content", label: "Content", icon: Package, group: INSTANCES },
  { id: "appearance", label: "Appearance", icon: Palette, group: LAUNCHER },
  {
    id: "preferences",
    label: "Preferences",
    icon: SlidersHorizontal,
    group: LAUNCHER,
  },
  { id: "notifications", label: "Notifications", icon: Bell, group: LAUNCHER },
  { id: "integrations", label: "Integrations", icon: Plug, group: LAUNCHER },
  { id: "storage", label: "Storage", icon: HardDrive, group: MAINTENANCE },
  {
    id: "troubleshooting",
    label: "Troubleshooting",
    icon: Hammer,
    group: MAINTENANCE,
  },
];

interface SettingsDialogProps {
  open: boolean;
  section: SettingsSection;
  info: LauncherInfo | null;
  form: SettingsForm;
  profile: Profile;
  session: Session;
  playing: boolean;
  busy: boolean;
  downloading: boolean;
  onSectionChange: (section: SettingsSection) => void;
  onOpenOptions: (instance: string) => void;
  onSignOut: (account: string) => void;
  onClose: () => void;
}

function Section({
  id,
  notice,
  form,
  partly = false,
  onClose,
  children,
}: {
  id: SettingsSection;
  notice?: string | false;
  form?: SettingsForm;
  partly?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const label = SECTIONS.find((section) => section.id === id)?.label;
  const [area, edges] = useScrollEdges<HTMLDivElement>();

  return (
    <TabsContent value={id} className="flex min-h-0 flex-col" tabIndex={-1}>
      <div className="relative z-10 shrink-0 px-7 pt-5">
        <div className="flex h-8 items-center justify-between gap-4">
          <h2 className="text-base font-semibold">{label}</h2>
          <CloseButton label="Close" onClick={onClose} />
        </div>
        <ScrollFade side="under" colour="from-background" shown={edges.above} />
      </div>
      <div ref={area} className="min-h-0 flex-1 overflow-y-auto">
        <div className="flex flex-col gap-5 px-7 pt-8 pb-5 group-data-[bar=shown]/bar:pb-22">
          {notice && (
            <Note tone="neutral" role="status">
              <Info className="text-muted-foreground size-4 shrink-0" />
              {notice}
            </Note>
          )}
          {form?.failed && (
            <ErrorState error={form.error} onRetry={form.retry}>
              {UNREAD}
            </ErrorState>
          )}
          {(!form?.failed || partly) && children}
        </div>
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
    <div className="-mx-2 -mt-3 -mb-2 flex shrink-0 items-center gap-2 px-3.5 py-3.5">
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
  profile,
  session,
  playing,
  busy,
  downloading,
  onSectionChange,
  onOpenOptions,
  onSignOut,
  onClose,
}: SettingsDialogProps) {
  const { draft } = form;
  const overrides = useOverrides(open);
  const content = useRef<HTMLDivElement>(null);
  const find = useFoundSetting(content);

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
        showCloseButton={false}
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
            <SettingsNav
              sections={SECTIONS}
              onFind={(found, setting) => {
                onSectionChange(found);
                find(setting.id);
              }}
            />
            {info && <AboutFooter info={info} />}
          </div>
          <div
            ref={content}
            className="group/bar relative flex min-w-0 flex-1 flex-col"
            data-bar={draft.changed || draft.saving ? "shown" : "hidden"}
          >
            <Section id="account" onClose={onClose}>
              <AccountRows
                profile={profile}
                accounts={session.accounts}
                downloading={downloading}
                adding={session.adding}
                onSwitch={session.switchTo}
                onAdd={session.addAccount}
                onSignOut={onSignOut}
              />
            </Section>
            <Section
              id="game"
              notice={playing && GAME_PLAYING}
              form={form}
              onClose={onClose}
            >
              <GameRows
                form={form}
                overrides={overrides}
                playing={playing}
                onOpenOptions={onOpenOptions}
              />
            </Section>
            <Section
              id="hooks"
              notice={playing && HOOKS_PLAYING}
              form={form}
              onClose={onClose}
            >
              <HooksRows
                form={form}
                overrides={overrides}
                playing={playing}
                onOpenOptions={onOpenOptions}
              />
            </Section>
            <Section id="content" form={form} onClose={onClose}>
              <ContentRows form={form} />
            </Section>
            <Section id="appearance" form={form} onClose={onClose}>
              <AppearanceRows form={form} />
            </Section>
            <Section id="preferences" form={form} onClose={onClose}>
              <PreferencesRows form={form} />
            </Section>
            <Section id="notifications" form={form} onClose={onClose}>
              <NotificationsRows form={form} />
            </Section>
            <Section id="integrations" form={form} partly onClose={onClose}>
              <IntegrationsRows form={form} />
            </Section>
            <Section id="storage" form={form} partly onClose={onClose}>
              <StorageRows form={form} open={open} busy={busy} />
            </Section>
            <Section id="troubleshooting" form={form} partly onClose={onClose}>
              <TroubleshootingRows form={form} busy={busy} />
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
