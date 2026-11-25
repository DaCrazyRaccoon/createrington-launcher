import { getInstancePackVersions, type PackVersion } from "@/lib/modpacks";
import {
  useInstallRounds,
  type InstallState,
} from "@/pages/modpack/versions/hooks/use-install-rounds";
import {
  usePagedList,
  type Paging,
} from "@/pages/modpack/versions/hooks/use-paged-list";

export interface PackVersionList extends Paging {
  files: PackVersion[];
  held: string | null;
  newest: string | null;
}

const PAGE_SIZE = 20;

export function usePackVersions(
  instance: string,
  active: boolean,
  action: InstallState,
): PackVersionList {
  const round = useInstallRounds(action);
  const { answer, ...paging } = usePagedList(
    (page) => getInstancePackVersions(instance, page),
    { key: instance, active, round, pageSize: PAGE_SIZE },
  );

  return {
    ...paging,
    files: answer?.files ?? [],
    held: answer?.held ?? null,
    newest: answer?.newest ?? null,
  };
}
