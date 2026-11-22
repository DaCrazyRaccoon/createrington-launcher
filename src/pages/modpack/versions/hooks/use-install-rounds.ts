import { useState } from "react";
import type { MainAction } from "@/hooks/use-main-action";

export type InstallState = Pick<
  MainAction,
  "installed" | "latest" | "busy" | "playing"
>;

export function useInstallRounds(action: InstallState): number {
  const installedState = `${action.installed}|${action.latest}`;
  const working = action.busy && !action.playing;
  const [rounds, setRounds] = useState(0);
  const [seenState, setSeenState] = useState(installedState);
  const [wasWorking, setWasWorking] = useState(working);
  if (working !== wasWorking) {
    setWasWorking(working);
    if (!working) {
      setSeenState(installedState);
      setRounds(rounds + 1);
    }
  } else if (!working && installedState !== seenState) {
    setSeenState(installedState);
    setRounds(rounds + 1);
  }
  return rounds;
}
