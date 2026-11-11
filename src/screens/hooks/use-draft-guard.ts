import { useEffect, useRef } from "react";
import type { InstanceState } from "@/hooks/use-instance";
import type { Navigation } from "@/hooks/use-navigation";
import { isSamePlayer } from "@/lib/auth";
import { onCloseRequested } from "@/lib/window";

interface DraftGuardInput {
  navigation: Navigation;
  state: InstanceState;
  settingsOpen: boolean;
}

export function useDraftGuard({
  navigation,
  state,
  settingsOpen,
}: DraftGuardInput) {
  const { action, settings, options, session, hidden } = state;
  const staying = useRef<() => boolean>(() => false);

  function stays(): boolean {
    if (settingsOpen && settings.draft.holds()) return true;
    return navigation.page === "options" && options.draft.holds();
  }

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

  function run() {
    if (!stays()) action.run();
  }

  function signOut(account: string) {
    const last = session.accounts.every((each) =>
      isSamePlayer(each.uuid, account),
    );
    if (last && stays()) return;
    session.signOut(account);
  }

  useEffect(() => {
    staying.current = stays;
  });

  useEffect(() => onCloseRequested(() => staying.current()), []);

  return { navigation: guarded, stays, run, signOut };
}
