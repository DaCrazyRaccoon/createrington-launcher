import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelSignIn,
  isTurnedAway,
  onMembershipChange,
  restoreSession,
  signIn,
  signOut,
  type AuthFailure,
  type Profile,
} from "@/lib/auth";
import { isFailure } from "@/lib/failure";
import { forgetPacks } from "@/lib/packs";

export type SessionView =
  | { status: "loading" }
  | { status: "signed-out"; error: AuthFailure | null }
  | { status: "waiting" }
  | { status: "signed-in"; profile: Profile };

export interface Session {
  view: SessionView;
  retrying: boolean;
  restore: () => void;
  retryApp: () => void;
  signIn: () => void;
  cancelSignIn: () => void;
  signOut: () => void;
  refuse: (error: AuthFailure) => void;
}

const QUIET_FAILURES: AuthFailure["kind"][] = ["cancelled", "in-progress"];
const RECHECK_AFTER_MS = 60_000;

function signedOut(error: unknown): SessionView {
  const visible =
    isFailure<AuthFailure>(error) && !QUIET_FAILURES.includes(error.kind);
  return { status: "signed-out", error: visible ? error : null };
}

function restoredView(): Promise<SessionView> {
  return restoreSession()
    .then((profile): SessionView =>
      profile ? { status: "signed-in", profile } : signedOut(null),
    )
    .catch(signedOut);
}

export function useSession(): Session {
  const [view, setView] = useState<SessionView>({ status: "loading" });
  const [retrying, setRetrying] = useState(false);
  const rechecked = useRef(0);

  useEffect(() => {
    void restoredView().then(setView);
  }, []);

  const retryApp = useCallback(() => {
    setRetrying(true);
    void restoredView()
      .then(setView)
      .finally(() => setRetrying(false));
  }, []);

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
    retrying,
    restore() {
      setView({ status: "loading" });
      void restoredView().then(setView);
    },
    retryApp,
    signIn() {
      setView({ status: "waiting" });
      signIn()
        .then((profile) => setView({ status: "signed-in", profile }))
        .catch((error: unknown) => setView(signedOut(error)));
    },
    cancelSignIn() {
      cancelSignIn().catch(() => setView(signedOut(null)));
    },
    signOut() {
      forgetPacks();
      signOut()
        .then(() => setView(signedOut(null)))
        .catch((error: unknown) => setView(signedOut(error)));
    },
    refuse(error) {
      forgetPacks();
      setView({ status: "signed-out", error });
    },
  };
}
