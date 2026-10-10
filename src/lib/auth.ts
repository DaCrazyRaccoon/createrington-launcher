import { invoke } from "./invoke";

export interface Profile {
  name: string;
  uuid: string;
  skinUrl: string | null;
  appReachable: boolean;
}

export type AuthFailureKind =
  | "not-configured"
  | "in-progress"
  | "cancelled"
  | "timed-out"
  | "browser"
  | "denied"
  | "redirect"
  | "session-expired"
  | "no-xbox-profile"
  | "region-not-supported"
  | "adult-verification"
  | "child-account"
  | "xbox"
  | "not-owned"
  | "network"
  | "response"
  | "service"
  | "store"
  | "listener"
  | "random"
  | "not-a-member"
  | "banned"
  | "app-unavailable"
  | "multiplayer-disabled"
  | "multiplayer-banned"
  | "update-required";

export interface AuthFailure {
  kind: AuthFailureKind;
  message: string;
}

export type SignInStep =
  "microsoft" | "xbox-live" | "xsts" | "minecraft" | "profile" | "membership";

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

export function signOut(): Promise<void> {
  return invoke<void>("auth_sign_out");
}
