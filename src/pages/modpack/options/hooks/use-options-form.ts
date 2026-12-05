import { useLatest } from "@/hooks/use-latest";
import { useLoaded } from "@/hooks/use-loaded";
import { refusal } from "@/lib/draft";
import { gameFieldOf } from "@/lib/game-form";
import { flagsOffChange, launcherKeyOf } from "@/lib/jvm";
import {
  JVM_RESET,
  optionsChangeOf,
  optionsRefusalOf,
  optionsValuesOf,
  rowChoiceOf,
  type OptionsValues,
  type OverrideRow,
} from "@/lib/options-form";
import {
  getOptions,
  saveOptions,
  type InstanceOptions,
  type LauncherValues,
  type OptionsChange,
} from "@/lib/settings";
import { showFailure } from "@/components/toasts/show";
import { useDraft, type Draft, type Store } from "@/hooks/use-draft";

export interface OptionsForm {
  stored: InstanceOptions | null;
  failed: boolean;
  error: unknown;
  draft: Draft<OptionsValues>;
  retry: () => void;
  choose: (row: OverrideRow, own: boolean) => void;
  reset: () => void;
  turnFlagsOff: () => void;
}

export function useOptionsForm(
  instance: string,
  removals: number,
  launcher: LauncherValues | null,
): OptionsForm {
  const shown = useLatest(instance);
  const launcherMb = launcher?.memory.launcherMb ?? null;
  const launcherKey = launcher ? launcherKeyOf(launcher) : null;
  const options = useLoaded(() => getOptions(instance), {
    key: instance,
    reloadOn: [removals, launcherKey],
  });
  const stored = options.failed ? null : options.value;

  function save(change: OptionsChange): Promise<void> {
    const of = instance;
    return saveOptions(of, change).then((answer) => {
      if (shown.current === of) options.change(() => answer);
    });
  }

  const saved =
    stored && optionsValuesOf(stored, launcherMb ?? stored.memory.launcherMb);

  const store: Store<OptionsValues> = (changes) => {
    if (!saved) return Promise.resolve();
    const full = { ...saved, ...changes };
    const refused = optionsRefusalOf(full);
    if (refused) return Promise.reject(refused);
    return save(optionsChangeOf(changes, full)).catch((error: unknown) => {
      throw refusal<OptionsValues>(gameFieldOf(error), error);
    });
  };

  const draft = useDraft(saved, `${instance}:${removals}`, store);

  return {
    stored,
    failed: options.failed,
    error: options.error,
    draft,
    retry: options.retry,
    choose(row, own) {
      draft.change(rowChoiceOf(row, own));
    },
    reset() {
      draft.change(JVM_RESET);
    },
    turnFlagsOff() {
      if (!stored) return;
      save(flagsOffChange(stored.jvm)).catch(showFailure);
    },
  };
}
