import type { InstanceState } from "@/hooks/use-instance";
import type { Navigation } from "@/hooks/use-navigation";
import { carryImport, type ImportStarted } from "@/lib/importing";
import { runsAtOnce, type OpenIntent } from "@/lib/main-action";
import { getPackInstance, type FeaturedPack } from "@/lib/packs";
import { showFailure } from "@/components/toasts/show";

interface InstanceOpeningInput {
  state: InstanceState;
  navigation: Navigation;
  stays: () => boolean;
  onOpenElsewhere: (instance: string, intent: OpenIntent) => Promise<boolean>;
  onSettingsLeft: () => void;
}

export function useInstanceOpening({
  state,
  navigation,
  stays,
  onOpenElsewhere,
  onSettingsLeft,
}: InstanceOpeningInput) {
  const { action, library, settings, options } = state;
  const instance = state.instance.id;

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

  function openOptions(id: string) {
    if (settings.draft.holds()) return;
    onSettingsLeft();
    if (id === instance) {
      navigation.go("options");
      return;
    }
    if (navigation.page === "options" && options.draft.holds()) return;
    onOpenElsewhere(id, "open")
      .then((opened) => {
        if (opened) navigation.go("options");
        else library.refresh();
      })
      .catch(showFailure);
  }

  function installPack(pack: FeaturedPack) {
    return getPackInstance(pack)
      .then((instance) => openInstance(instance.id, "install"))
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

  return { openInstance, openOptions, installPack, imported };
}
