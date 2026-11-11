import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelSignIn,
  getAccounts,
  isTurnedAway,
  onMembershipChange,
  restoreSession,
  isSamePlayer,
  signIn,
  signOut,
  switchAccount,
  takeRanOut,
  type Account,
  type AuthFailure,
  type Profile,
} from "@/lib/auth";
import { isFailure } from "@/lib/failure";
import { forgetPacks } from "@/lib/packs";
import { showFailure } from "@/lib/toasts";

export type SessionView =
  | { status: "loading" }
  | { status: "signed-out"; error: AuthFailure | null }
  | { status: "waiting" }
  | { status: "signed-in"; profile: Profile };

export interface Session {
  view: SessionView;
  accounts: Account[];
  adding: boolean;
  retrying: boolean;
  restore: () => void;
  retryApp: () => void;
  signIn: () => void;
  cancelSignIn: () => void;
  signOut: (account?: string) => void;
  switchTo: (account: string) => void;
  addAccount: () => void;
  cancelAdding: () => void;
  refuse: (error: AuthFailure) => void;
}

const QUIET_FAILURES: AuthFailure["kind"][] = ["cancelled", "in-progress"];
const RECHECK_AFTER_MS = 60_000;

function isQuiet(error: unknown): boolean {
  return isFailure<AuthFailure>(error) && QUIET_FAILURES.includes(error.kind);
}

function signedOut(error: unknown): SessionView {
  const visible = isFailure<AuthFailure>(error) && !isQuiet(error);
  return { status: "signed-out", error: visible ? error : null };
}

function restoredView(): Promise<SessionView> {
  return restoreSession()
    .then((profile): SessionView =>
      profile ? { status: "signed-in", profile } : signedOut(null),
    )
    .catch(signedOut);
}

function isUnchanged(next: Profile, shown: Profile): boolean {
  return (Object.keys(next) as (keyof Profile)[]).every(
    (key) => next[key] === shown[key],
  );
}

function sayRanOut() {
  void takeRanOut()
    .then((accounts) =>
      accounts.forEach((account) =>
        showFailure({
          kind: "session-expired",
          message: `The sign-in of ${account.name} has expired. Add the account again to play as it.`,
        }),
      ),
    )
    .catch(() => undefined);
}

export function useSession(): Session {
  const [view, setView] = useState<SessionView>({ status: "loading" });
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [adding, setAdding] = useState(false);
  const [retrying, setRetrying] = useState(false);
  const rechecked = useRef(0);
  const turn = useRef(0);

  const reloadAccounts = useCallback(() => {
    void getAccounts()
      .then((listed) => setAccounts(listed.accounts))
      .catch(() => undefined);
  }, []);

  const settle = useCallback(
    (asked: number, next: SessionView) => {
      if (asked !== turn.current) return;
      setView(next);
      reloadAccounts();
      sayRanOut();
    },
    [reloadAccounts],
  );

  const restoreNow = useCallback(() => {
    const asked = ++turn.current;
    return restoredView().then((next) => settle(asked, next));
  }, [settle]);

  const renewAfterSwitch = useCallback(
    (shown: Profile) => {
      const asked = ++turn.current;
      forgetPacks();
      setView({ status: "signed-in", profile: shown });
      reloadAccounts();
      restoreSession()
        .then((profile) => {
          if (profile && !isSamePlayer(profile.uuid, shown.uuid)) forgetPacks();
          settle(
            asked,
            profile ? { status: "signed-in", profile } : signedOut(null),
          );
        })
        .catch((error: unknown) => {
          if (asked !== turn.current) return;
          showFailure(error);
          reloadAccounts();
        });
    },
    [reloadAccounts, settle],
  );

  useEffect(() => {
    void restoreNow();
  }, [restoreNow]);

  const retryApp = useCallback(() => {
    setRetrying(true);
    void restoreNow().finally(() => setRetrying(false));
  }, [restoreNow]);

  const turnedAway =
    view.status === "signed-in" && isTurnedAway(view.profile.membership);
  useEffect(() => {
    if (!turnedAway) return;
    const recheck = () => {
      const now = Date.now();
      if (now - rechecked.current < RECHECK_AFTER_MS) return;
      rechecked.current = now;
      retryApp();
    };
    window.addEventListener("focus", recheck);
    return () => window.removeEventListener("focus", recheck);
  }, [turnedAway, retryApp]);

  const offline =
    view.status === "signed-in" && view.profile.offline ? view.profile : null;
  useEffect(() => {
    if (!offline) return;
    const retry = () => {
      const asked = turn.current;
      restoreSession()
        .then((profile) => {
          if (asked !== turn.current) return;
          if (profile && isUnchanged(profile, offline)) return;
          if (profile && !isSamePlayer(profile.uuid, offline.uuid))
            forgetPacks();
          settle(
            asked,
            profile ? { status: "signed-in", profile } : signedOut(null),
          );
        })
        .catch((error: unknown) =>
          getAccounts().then((listed) => {
            if (asked !== turn.current) return;
            const kept = listed.accounts.some((account) =>
              isSamePlayer(account.uuid, offline.uuid),
            );
            if (!kept) settle(asked, signedOut(error));
          }),
        )
        .catch(() => undefined);
    };
    const timer = window.setInterval(retry, RECHECK_AFTER_MS);
    window.addEventListener("online", retry);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("online", retry);
    };
  }, [offline, settle]);

  useEffect(
    () =>
      onMembershipChange((membership) =>
        setView((now) =>
          now.status === "signed-in" && now.profile.membership !== membership
            ? { status: "signed-in", profile: { ...now.profile, membership } }
            : now,
        ),
      ),
    [],
  );

  return {
    view,
    accounts,
    adding,
    retrying,
    restore() {
      setView({ status: "loading" });
      void restoreNow();
    },
    retryApp,
    signIn() {
      const asked = ++turn.current;
      setView({ status: "waiting" });
      signIn()
        .then((profile) => settle(asked, { status: "signed-in", profile }))
        .catch((error: unknown) => settle(asked, signedOut(error)));
    },
    cancelSignIn() {
      cancelSignIn().catch(() => setView(signedOut(null)));
    },
    signOut(account) {
      const active =
        view.status === "signed-in" &&
        (account === undefined || isSamePlayer(account, view.profile.uuid));
      if (active) forgetPacks();
      signOut(account)
        .then((next) => {
          if (!active) return reloadAccounts();
          if (next) return renewAfterSwitch(next);
          settle(++turn.current, signedOut(null));
        })
        .catch((error: unknown) => {
          if (active) settle(++turn.current, signedOut(error));
          else showFailure(error);
        });
    },
    switchTo(account) {
      switchAccount(account).then(renewAfterSwitch).catch(showFailure);
    },
    addAccount() {
      setAdding(true);
      signIn()
        .then((profile) => {
          ++turn.current;
          forgetPacks();
          setView({ status: "signed-in", profile });
          reloadAccounts();
        })
        .catch((error: unknown) => {
          if (!isQuiet(error)) showFailure(error);
        })
        .finally(() => setAdding(false));
    },
    cancelAdding() {
      cancelSignIn().catch(() => undefined);
    },
    refuse(error) {
      forgetPacks();
      const asked = ++turn.current;
      void restoredView().then((next) =>
        settle(
          asked,
          next.status === "signed-in" ? next : { status: "signed-out", error },
        ),
      );
    },
  };
}
