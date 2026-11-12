import { follow } from "./events";
import type { InstallOutcome } from "./generated/InstallOutcome";
import type { InstallStatus } from "./generated/InstallStatus";
import type { InstanceStatus } from "./generated/InstanceStatus";
import type { PackState } from "./generated/PackState";
import { invokeFor, invokeInTurn, stopWaitingRuns } from "./instances";

export type { InstallFailure } from "./generated/InstallFailure";
export type { InstallFailureKind } from "./generated/InstallFailureKind";
export type { LoaderKind } from "./generated/LoaderKind";
export type { ManualFile } from "./generated/ManualFile";
export type { PackAction } from "./generated/PackAction";
export type { ProgressSnapshot } from "./generated/ProgressSnapshot";
export type { ReleaseGame } from "./generated/ReleaseGame";
export type { Step } from "./generated/Step";
export type { Waiting } from "./generated/Waiting";
export type { InstallOutcome, InstallStatus, PackState };

const INSTALL_STATUS_EVENT = "install-status";

export function startInstall(
  instance: string,
  notify = true,
): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_start", instance, { notify });
}

export function installRelease(
  instance: string,
  version: string,
): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_release", instance, { version });
}

export function installNewest(instance: string): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_newest", instance);
}

export function repairInstall(instance: string): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_repair", instance);
}

export function cancelInstall(instance: string): Promise<boolean> {
  stopWaitingRuns(instance);
  return invokeFor<boolean>("install_cancel", instance);
}

export function getInstallStatus(instance: string): Promise<InstallStatus> {
  return invokeFor<InstallStatus>("install_status", instance);
}

export function onInstallStatus(
  instance: string,
  listener: (status: InstallStatus) => void,
): () => void {
  return follow<InstanceStatus>(
    INSTALL_STATUS_EVENT,
    () => getInstallStatus(instance).then((status) => ({ instance, status })),
    (now) => listener(now.status),
    (now) => now.instance === instance,
  );
}

export function removePack(instance: string): Promise<void> {
  return invokeInTurn<void>("pack_remove", instance);
}

export function getPackState(
  instance: string,
  askApp: boolean,
): Promise<PackState> {
  return invokeFor<PackState>("pack_state", instance, { askApp });
}
