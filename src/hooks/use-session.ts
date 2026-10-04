import { useEffect, useState } from "react";
import {
  cancelSignIn,
  restoreSession,
  signIn,
  signOut,
  type AuthFailure,
  type Profile,
} from "../lib/auth";
import { isFailure } from "../lib/failure";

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

function signedOut(error: unknown): SessionView {
  const visible =
    isFailure<AuthFailure>(error) && !QUIET_FAILURES.includes(error.kind);
  return { status: "signed-out", error: visible ? error : null };
}

function restored(profile: Profile | null): SessionView {
  return profile ? { status: "signed-in", profile } : signedOut(null);
}

export function useSession(): Session {
  const [view, setView] = useState<SessionView>({ status: "loading" });
  const [retrying, setRetrying] = useState(false);

  useEffect(() => {
    restoreSession()
      .then((profile) => setView(restored(profile)))
      .catch((error: unknown) => setView(signedOut(error)));
  }, []);

  return {
    view,
    retrying,
    restore() {
      setView({ status: "loading" });
      restoreSession()
        .then((profile) => setView(restored(profile)))
        .catch((error: unknown) => setView(signedOut(error)));
    },
    retryApp() {
      setRetrying(true);
      restoreSession()
        .then((profile) => setView(restored(profile)))
        .catch((error: unknown) => setView(signedOut(error)))
        .finally(() => setRetrying(false));
    },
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
      signOut()
        .then(() => setView(signedOut(null)))
        .catch((error: unknown) => setView(signedOut(error)));
    },
    refuse(error) {
      setView({ status: "signed-out", error });
    },
  };
}
