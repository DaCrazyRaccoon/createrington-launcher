import { useEffect, useRef, type RefObject } from "react";
import { useMainAction, type MainAction } from "@/hooks/use-main-action";
import type { Navigation } from "@/hooks/use-navigation";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { actionShare, actionStage } from "@/lib/announce";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { Instance } from "@/lib/instances";
import { canAskSite } from "@/lib/main-action";
import type { Modpack } from "@/lib/modpack";
import { showBackedUp, showFinished } from "@/components/toasts/show";

interface InstanceActionInput {
  instance: Instance;
  profile: Profile;
  session: Session;
  modpack: Modpack;
  navigation: Navigation;
  curseforge: CurseforgeAccess | null;
  latest: RefObject<MainAction | null>;
  onInstanceRemoved: () => Promise<void>;
  onInstanceDescribed: () => void;
}

export function useInstanceAction({
  instance,
  profile,
  session,
  modpack,
  navigation,
  curseforge,
  latest,
  onInstanceRemoved,
  onInstanceDescribed,
}: InstanceActionInput): MainAction {
  const open = useRef(instance.id);
  useEffect(() => {
    open.current = instance.id;
  });
  const action = useMainAction({
    instance: instance.id,
    ours: instance.origin.source === "createrington",
    membership: profile.membership,
    askApp: canAskSite(instance.origin, profile, curseforge),
    onRefused: session.refuse,
    onGone: (removed) => {
      if (removed === instance.id) navigation.go("library");
      return onInstanceRemoved();
    },
    onFinished: (finished) => {
      const finishedFor = instance.id;
      showFinished(finished, modpack.name, () => {
        const now = latest.current;
        if (now && open.current === finishedFor && !now.busy) now.run();
      });
    },
    onBackedUp: (made) => showBackedUp(made, modpack.name),
    onDescribed: onInstanceDescribed,
  });
  const progress = action.working ? action.progress : null;
  useProgressAnnouncement(
    progress ? actionStage(action.label, progress) : null,
    progress ? actionShare(progress) : null,
  );
  return action;
}
