import { useEffect } from "react";
import type { Instance } from "@/lib/instances";
import { reportNoPage, reportPage } from "@/lib/launcher";
import type { Page } from "@/hooks/use-navigation";

export function usePresencePage(instance: Instance, page: Page) {
  const { id, name } = instance;
  const icon = instance.project?.iconUrl ?? null;

  useEffect(() => {
    reportPage(id, page).catch(() => undefined);
  }, [id, name, icon, page]);

  useEffect(
    () => () => {
      reportNoPage().catch(() => undefined);
    },
    [],
  );
}
