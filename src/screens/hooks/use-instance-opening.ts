import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation } from "@/hooks/use-navigation";
import { carryImport, type ImportStarted } from "@/lib/importing";
import { runsAtOnce, type OpenIntent } from "@/lib/mainAction";
import { instanceOfPack, type FeaturedPack } from "@/lib/packs";
import { showFailure } from "@/lib/toasts";
import type { Library } from "@/pages/library/hooks/use-library";

interface InstanceOpeningInput {
  instance: string;
  navigation: Navigation;
  action: MainAction;
  library: Library;
  stays: () => boolean;
  onOpenElsewhere: (instance: string, intent: OpenIntent) => Promise<boolean>;
}

export function useInstanceOpening({
  instance,
  navigation,
  action,
  library,
  stays,
  onOpenElsewhere,
}: InstanceOpeningInput) {
  function openInstance(id: string, intent: OpenIntent): Promise<void> {
    if (stays()) return Promise.resolve();
    if (id !== instance) {
      return onOpenElsewhere(id, intent).then((opened) => {
        if (opened) navigation.go("overview");
        else library.refresh();
      });
    }
    navigation.go("overview");
    if (!action.busy && runsAtOnce(intent, action.action)) action.run();
    return Promise.resolve();
  }

  function installPack(pack: FeaturedPack) {
    return instanceOfPack(pack)
      .then((created) => openInstance(created.id, "install"))
      .catch((error: unknown) => {
        library.refresh();
        throw error;
      });
  }

  function imported({ instance: started, installs }: ImportStarted) {
    if (installs) return openInstance(started.id, "install");
    carryImport(started.id).catch(showFailure);
    return openInstance(started.id, "open");
  }

  return { openInstance, installPack, imported };
}
