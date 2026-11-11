import { listen } from "@tauri-apps/api/event";
import type { Account } from "./generated/Account";
import type { Accounts } from "./generated/Accounts";
import type { Membership } from "./generated/Membership";
import type { Profile } from "./generated/Profile";
import type { SignInStep } from "./generated/SignInStep";
import { invoke } from "./invoke";

export type { AuthFailure } from "./generated/AuthFailure";
export type { Account, Accounts, Membership, Profile, SignInStep };

const MEMBERSHIP_EVENT = "membership";

export function isMember(membership: Membership): boolean {
  return membership === "member";
}

export function isTurnedAway(membership: Membership): boolean {
  return membership === "not-a-member" || membership === "banned";
}

export function getSignInStep(): Promise<SignInStep | null> {
  return invoke<SignInStep | null>("auth_step");
}

export function restoreSession(): Promise<Profile | null> {
  return invoke<Profile | null>("auth_restore");
}

export function signIn(): Promise<Profile> {
  return invoke<Profile>("auth_sign_in");
}

export function cancelSignIn(): Promise<void> {
  return invoke<void>("auth_cancel_sign_in");
}

export function signOut(account?: string): Promise<Profile | null> {
  return invoke<Profile | null>("auth_sign_out", { account: account ?? null });
}

export function switchAccount(account: string): Promise<Profile> {
  return invoke<Profile>("auth_switch", { account });
}

export function getAccounts(): Promise<Accounts> {
  return invoke<Accounts>("auth_accounts");
}

export function takeRanOut(): Promise<Account[]> {
  return invoke<Account[]>("auth_ran_out");
}

export function isSamePlayer(uuid: string, other: string): boolean {
  const plain = (id: string) => id.replace(/-/g, "").toLowerCase();
  return plain(uuid) === plain(other);
}

export function onMembershipChange(
  listener: (membership: Membership) => void,
): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  listen<Membership>(MEMBERSHIP_EVENT, (event) => listener(event.payload))
    .then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    })
    .catch(() => undefined);
  return () => {
    gone = true;
    stop?.();
  };
}
