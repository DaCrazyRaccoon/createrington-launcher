import { useEffect, useRef, type RefObject } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import { onCloseRequested } from "@/lib/window";

interface DraftGuardInput {
  navigation: Navigation;
  action: MainAction;
  latestRef: RefObject<MainAction | null>;
  stays: () => boolean;
  hidden: Page[];
}

export function useDraftGuard({
  navigation,
  action,
  latestRef,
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
    latestRef.current = action;
    staying.current = stays;
  });

  useEffect(() => onCloseRequested(() => staying.current()), []);

  return { guarded, sidebarAction };
}
