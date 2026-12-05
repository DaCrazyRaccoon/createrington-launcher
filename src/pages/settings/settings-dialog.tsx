import { useRef, type ReactNode } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  Dialog,
  DialogDescription,
  DialogTitle,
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
  type LucideIcon,
} from "lucide-react";
import icon from "../../../src-tauri/icons/icon.png";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import { channelName, type LauncherInfo } from "@/lib/launcher";
import type { SettingsSection } from "@/lib/settings-search";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { AccountRows } from "@/pages/settings/components/account-rows";
import { AppearanceRows } from "@/pages/settings/components/appearance-rows";
import { ContentRows } from "@/pages/settings/components/content-rows";
import { GameRows } from "@/pages/settings/components/game-rows";
import { HooksRows } from "@/pages/settings/components/hooks-rows";
import { IntegrationsRows } from "@/pages/settings/components/integrations-rows";
import { NotificationsRows } from "@/pages/settings/components/notifications-rows";
import { PreferencesRows } from "@/pages/settings/components/preferences-rows";
import {
  SettingsNav,
  type NavSection,
} from "@/pages/settings/components/settings-nav";
import { StorageRows } from "@/pages/settings/components/storage-rows";
import { TroubleshootingRows } from "@/pages/settings/components/troubleshooting-rows";
import { ScrollFade } from "@/pages/settings/components/scroll-fade";
import { useFoundSetting } from "@/pages/settings/hooks/use-found-setting";
import { useOverrides } from "@/pages/settings/hooks/use-overrides";
import { useScrollEdges } from "@/pages/settings/hooks/use-scroll-edges";
import {
  SettingsContext,
  useSettings,
} from "@/pages/settings/hooks/use-settings";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { Tabs } from "@/components/ui/tabs";
import { SaveBar } from "@/components/save-bar";
import { CloseButton } from "@/components/ui/close-button";
import { DialogContent } from "@/components/ui/dialog";
import { ErrorState } from "@/components/ui/empty-state";
import { Note } from "@/components/ui/note";

const INSTANCES = msg({
  message: "Instances",
  comment: "Group of settings sections that apply to every instance",
});
const LAUNCHER = msg({
  message: "Launcher",
  context: "Settings group",
  comment: "Group of settings sections about the launcher itself",
});
const MAINTENANCE = msg`Maintenance`;

const SECTIONS: {
  id: SettingsSection;
  label: MessageDescriptor;
  icon: LucideIcon;
  group?: MessageDescriptor;
}[] = [
  { id: "account", label: msg`Account`, icon: UserRound },
  {
    id: "game",
    label: msg({
      message: "Minecraft",
      comment: "Settings section of the game; the name of the game",
    }),
    icon: Gamepad2,
    group: INSTANCES,
  },
  { id: "hooks", label: msg`Launch hooks`, icon: Terminal, group: INSTANCES },
  { id: "content", label: msg`Content`, icon: Package, group: INSTANCES },
  { id: "appearance", label: msg`Appearance`, icon: Palette, group: LAUNCHER },
  {
    id: "preferences",
    label: msg`Preferences`,
    icon: SlidersHorizontal,
    group: LAUNCHER,
  },
  {
    id: "notifications",
    label: msg`Notifications`,
    icon: Bell,
    group: LAUNCHER,
  },
  { id: "integrations", label: msg`Integrations`, icon: Plug, group: LAUNCHER },
  { id: "storage", label: msg`Storage`, icon: HardDrive, group: MAINTENANCE },
  {
    id: "troubleshooting",
    label: msg`Troubleshooting`,
    icon: Hammer,
    group: MAINTENANCE,
  },
];

function navSectionsOf(sections: typeof SECTIONS): NavSection[] {
  return sections.map(({ id, label, icon, group }) => ({
    id,
    label: i18n._(label),
    icon,
    group: group && i18n._(group),
  }));
}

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
  needs = "all",
  onClose,
  children,
}: {
  id: SettingsSection;
  notice?: string | false;
  needs?: "all" | "some" | "none";
  onClose: () => void;
  children: ReactNode;
}) {
  const { form } = useSettings();
  const unread = form.failed && needs !== "none";
  const label = SECTIONS.find((section) => section.id === id)?.label;
  const title = label && i18n._(label);
  const [area, edges] = useScrollEdges<HTMLDivElement>();

  return (
    <TabsContent value={id} className="flex min-h-0 flex-col" tabIndex={-1}>
      <div className="relative z-10 shrink-0 px-7 pt-5">
        <div className="flex h-8 items-center justify-between gap-4">
          <h2 className="text-base font-semibold">{title}</h2>
          <CloseButton label={t`Close`} onClick={onClose} />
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
          {unread && (
            <ErrorState error={form.error} onRetry={form.retry}>
              {t`Could not load the settings.`}
            </ErrorState>
          )}
          {(!unread || needs === "some") && children}
        </div>
      </div>
    </TabsContent>
  );
}

function AboutFooter({ info }: { info: LauncherInfo }) {
  const version = info.version;
  const channel = channelName(info.channel);
  const release =
    info.channel === "production"
      ? t`v${version}`
      : t`v${version} · ${channel}`;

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
          onValueChange={onSectionChange}
        >
          <div className="bg-sidebar border-border flex w-52 shrink-0 flex-col gap-3 border-r p-2">
            <div className="flex h-12 items-center px-2.5">
              <DialogTitle className="text-base">{t`Settings`}</DialogTitle>
              <DialogDescription className="sr-only">
                {t`Settings of the launcher`}
              </DialogDescription>
            </div>
            <SettingsNav
              sections={navSectionsOf(SECTIONS)}
              onFind={(found, setting) => {
                onSectionChange(found);
                find(setting.id);
              }}
            />
            {info && <AboutFooter info={info} />}
          </div>
          <SettingsContext.Provider
            value={{ form, overrides, playing, onOpenOptions }}
          >
            <div
              ref={content}
              className="group/bar relative flex min-w-0 flex-1 flex-col"
              data-bar={draft.changed || draft.saving ? "shown" : "hidden"}
            >
              <Section id="account" needs="none" onClose={onClose}>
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
                notice={playing && t`Close the game to change launch settings`}
                onClose={onClose}
              >
                <GameRows />
              </Section>
              <Section
                id="hooks"
                notice={playing && t`Close the game to change launch hooks`}
                onClose={onClose}
              >
                <HooksRows />
              </Section>
              <Section id="content" onClose={onClose}>
                <ContentRows />
              </Section>
              <Section id="appearance" onClose={onClose}>
                <AppearanceRows />
              </Section>
              <Section id="preferences" onClose={onClose}>
                <PreferencesRows />
              </Section>
              <Section id="notifications" onClose={onClose}>
                <NotificationsRows />
              </Section>
              <Section id="integrations" onClose={onClose}>
                <IntegrationsRows />
              </Section>
              <Section id="storage" needs="some" onClose={onClose}>
                <StorageRows open={open} busy={busy} />
              </Section>
              <Section id="troubleshooting" needs="some" onClose={onClose}>
                <TroubleshootingRows busy={busy} />
              </Section>
              <SaveBar
                draft={draft}
                fade="from-background"
                className="inset-x-7"
              />
            </div>
          </SettingsContext.Provider>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
