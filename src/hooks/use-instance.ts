import { createContext, useContext } from "react";
import type { Downloads } from "@/hooks/use-downloads";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Page } from "@/hooks/use-navigation";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { Instance } from "@/lib/instances";
import type { Modpack } from "@/lib/modpack";
import type { ContentPreferences } from "@/lib/settings";
import type { Library } from "@/pages/library/hooks/use-library";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentUpdatesByPath } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import type { Schematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";
import type { Servers } from "@/pages/servers/hooks/use-servers";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";

export interface InstanceState {
  instance: Instance;
  profile: Profile;
  session: Session;
  modpack: Modpack;
  curseforge: CurseforgeAccess | null;
  action: MainAction;
  settings: SettingsForm;
  options: OptionsForm;
  releases: Releases;
  packVersions: PackVersionList | null;
  contents: Contents;
  updates: ContentUpdatesByPath;
  content: ContentPreferences;
  contentActions: ContentActions;
  servers: Servers;
  screenshots: Screenshots;
  saves: Saves;
  schematics: Schematics;
  share: LogShare;
  downloads: Downloads;
  library: Library;
  hidden: Page[];
}

export const InstanceContext = createContext<InstanceState | null>(null);

export function useInstance(): InstanceState {
  const state = useContext(InstanceContext);
  if (!state) throw new Error("useInstance is called outside the main screen");
  return state;
}
