import { useEffect, useRef, type RefObject } from "react";
import { useCurseforgeAccess } from "@/screens/hooks/use-curseforge-access";
import { useDownloads } from "@/hooks/use-downloads";
import type { InstanceState } from "@/hooks/use-instance";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import type { Instance } from "@/lib/instances";
import { hiddenPages } from "@/lib/settings";
import { useLibrary } from "@/pages/library/hooks/use-library";
import { useOptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { useSettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { useAppearance } from "@/screens/hooks/use-appearance";
import { useGamePages } from "@/screens/hooks/use-game-pages";
import { useInstanceAction } from "@/screens/hooks/use-instance-action";
import { useModpack } from "@/screens/hooks/use-modpack";
import { usePackPages } from "@/screens/hooks/use-pack-pages";

interface InstanceStateInput {
  instance: Instance;
  profile: Profile;
  session: Session;
  navigation: Navigation;
  onInstanceRemoved: () => Promise<void>;
  onInstanceDescribed: () => void;
}

export interface OwnedInstanceState extends InstanceState {
  latest: RefObject<MainAction | null>;
}

export function useInstanceState({
  instance,
  profile,
  session,
  navigation,
  onInstanceRemoved,
  onInstanceDescribed,
}: InstanceStateInput): OwnedInstanceState {
  const page = navigation.page;
  const modpack = useModpack(instance);
  const latest = useRef<MainAction | null>(null);
  const curseforge = useCurseforgeAccess(profile.membership);
  const action = useInstanceAction({
    instance,
    profile,
    session,
    modpack,
    navigation,
    curseforge,
    latest,
    onInstanceRemoved,
    onInstanceDescribed,
  });
  const settings = useSettingsForm();
  const options = useOptionsForm(instance.id, action.removals, settings.stored);
  const pack = usePackPages({
    instance,
    page,
    action,
    stored: settings.stored,
    options,
    onRefused: session.refuse,
  });
  const game = useGamePages({ instance: instance.id, page, action });
  const downloads = useDownloads(instance.id, modpack.name, action);
  const library = useLibrary(
    instance,
    action,
    downloads.active,
    profile,
    curseforge,
    page === "library",
  );
  useAppearance({ stored: settings.stored });
  useEffect(() => {
    latest.current = action;
  });
  const hidden: Page[] = [
    ...hiddenPages(settings.stored),
    ...(game.schematicsShown ? [] : (["schematics"] as const)),
  ];

  return {
    instance,
    profile,
    session,
    modpack,
    curseforge,
    action,
    settings,
    options,
    ...pack,
    servers: game.servers,
    screenshots: game.screenshots,
    saves: game.saves,
    schematics: game.schematics,
    share: game.logShare,
    downloads,
    library,
    hidden,
    latest,
  };
}
