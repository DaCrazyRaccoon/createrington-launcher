import { useEffect, useRef } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import { onCloseRequested } from "@/lib/window";

interface DraftGuardInput {
  navigation: Navigation;
  action: MainAction;
  stays: () => boolean;
  hidden: Page[];
}

export function useDraftGuard({
  navigation,
  action,
  stays,
  hidden,
}: DraftGuardInput) {
  const staying = useRef<() => boolean>(() => false);

  const guarded: Navigation = {
    ...navigation,
    go(page) {
      if (hidden.includes(page)) return;
      if (page === navigation.page || !stays()) navigation.go(page);
    },
    back() {
      if (!stays()) navigation.back();
    },
    forward() {
      if (!stays()) navigation.forward();
    },
  };
  const sidebarAction: MainAction = {
    ...action,
    run() {
      if (!stays()) action.run();
    },
  };

  useEffect(() => {
    staying.current = stays;
  });

  useEffect(() => onCloseRequested(() => staying.current()), []);

  return { guarded, sidebarAction };
}
