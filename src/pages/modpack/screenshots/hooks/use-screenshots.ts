import { useLoaded } from "@/hooks/use-loaded";
import { useStops } from "@/hooks/use-stops";
import {
  copyScreenshot,
  deleteScreenshot,
  listScreenshots,
  openScreenshotsFolder,
  revealScreenshot,
  type ScreenshotRow,
} from "@/lib/screenshots";
import { showFailure } from "@/components/toasts/show";

export interface Screenshots {
  rows: ScreenshotRow[] | null;
  failed: boolean;
  error: unknown;
  retry: () => void;
  remove: (name: string) => Promise<boolean>;
  copy: (name: string) => Promise<boolean>;
  reveal: (name: string) => void;
  openFolder: () => void;
}

export function useScreenshots(
  instance: string,
  active: boolean,
  playing: boolean,
): Screenshots {
  const stops = useStops(playing);
  const list = useLoaded(() => listScreenshots(instance), {
    key: instance,
    active,
    reloadOn: [stops],
  });

  return {
    rows: list.value,
    failed: list.failed,
    error: list.error,
    retry: list.retry,
    async remove(name) {
      try {
        await deleteScreenshot(instance, name);
      } catch (error) {
        showFailure(error);
        return false;
      }
      list.change((rows) => rows.filter((row) => row.name !== name));
      return true;
    },
    async copy(name) {
      try {
        await copyScreenshot(instance, name);
        return true;
      } catch (error) {
        showFailure(error);
        return false;
      }
    },
    reveal(name) {
      revealScreenshot(instance, name).catch(showFailure);
    },
    openFolder() {
      openScreenshotsFolder(instance).catch(showFailure);
    },
  };
}
