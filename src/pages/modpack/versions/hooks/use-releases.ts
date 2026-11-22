import type { AuthFailure } from "@/lib/auth";
import { isFailure } from "@/lib/failure";
import type { InstallFailure } from "@/lib/install";
import { getPackReleases, type PackRelease } from "@/lib/releases";
import {
  useInstallRounds,
  type InstallState,
} from "@/pages/modpack/versions/hooks/use-install-rounds";
import {
  usePagedList,
  type Paging,
} from "@/pages/modpack/versions/hooks/use-paged-list";

export interface Releases extends Paging {
  releases: PackRelease[];
}

const PAGE_SIZE = 10;
const FRESH_FOR_MS = 5 * 60 * 1000;

export function useReleases(
  instance: string,
  active: boolean,
  action: InstallState,
  onRefused: (error: AuthFailure) => void,
): Releases {
  const round = useInstallRounds(action);
  const { answer, ...paging } = usePagedList(
    (page) => getPackReleases(instance, page, PAGE_SIZE),
    {
      key: instance,
      active,
      round,
      pageSize: PAGE_SIZE,
      freshForMs: FRESH_FOR_MS,
      onFailure(error) {
        if (!isFailure<InstallFailure>(error)) return;
        if (error.kind === "signed-out") {
          onRefused({ kind: "session-expired", message: error.message });
        }
      },
    },
  );

  return { ...paging, releases: answer?.releases ?? [] };
}
