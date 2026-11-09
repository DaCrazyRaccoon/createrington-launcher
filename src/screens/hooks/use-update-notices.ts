import { useEffect, useRef } from "react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { setWantedNotices, wantedNotices } from "@/lib/notices";
import type { LauncherValues } from "@/lib/settings";
import { showFailure, showUpdate } from "@/lib/toasts";

interface UpdateNoticesInput {
  stored: LauncherValues | null;
  launcher: LauncherUpdate;
  instance: string;
  modpack: string;
  packUpdate: string | null;
  contentUpdates: number;
  onContents: boolean;
  onUpdatePack: () => void;
  onOpenContents: () => void;
}

function updatesText(count: number): string {
  return count === 1 ? "1 update" : `${count} updates`;
}

export function useUpdateNotices(input: UpdateNoticesInput): void {
  const latest = useRef(input);
  const { stored, launcher, instance, modpack, packUpdate } = input;
  const { contentUpdates, onContents } = input;
  const ready = stored !== null && !launcher.holding;
  const offer = launcher.required ? null : launcher.available;
  const version = offer?.version ?? null;
  const offered = offer !== null && !offer.installing && offer.error === null;
  const manual = offer?.manual ?? false;
  const failure = offer?.error ?? null;

  useEffect(() => {
    latest.current = input;
  });

  useEffect(() => {
    if (stored) setWantedNotices(wantedNotices(stored));
  }, [stored]);

  useEffect(() => {
    if (!ready || !offered || version === null) return;
    showUpdate({
      key: `launcher:${version}`,
      title: "Launcher update available",
      description: `Version ${version}`,
      sentence: `Version ${version} of the launcher is available.`,
      action: {
        label: manual ? "Download" : "Update",
        onClick: () => latest.current.launcher.install(),
      },
    });
  }, [ready, offered, version, manual]);

  useEffect(() => {
    if (!ready || failure === null) return;
    showFailure(failure, {
      label: "Download",
      onClick: () => latest.current.launcher.download(),
    });
  }, [ready, failure]);

  useEffect(() => {
    if (!ready || packUpdate === null) return;
    showUpdate({
      key: `pack:${instance}:${packUpdate}`,
      title: "Modpack update available",
      description: `${modpack} ${packUpdate}`,
      sentence: `${modpack} ${packUpdate} is available.`,
      action: {
        label: "Update",
        onClick: () => latest.current.onUpdatePack(),
      },
    });
  }, [ready, instance, modpack, packUpdate]);

  useEffect(() => {
    if (!ready || contentUpdates === 0 || onContents) return;
    showUpdate({
      key: `content:${instance}`,
      title: "Content updates available",
      description: `${updatesText(contentUpdates)} for ${modpack}`,
      sentence: `${modpack} has ${updatesText(contentUpdates)} for its content.`,
      action: {
        label: "View",
        onClick: () => latest.current.onOpenContents(),
      },
    });
  }, [ready, instance, modpack, contentUpdates, onContents]);
}
