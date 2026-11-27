import { useEffect, useRef } from "react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { counted } from "@/lib/format";
import { setWantedNotices, wantedNotices } from "@/lib/notices";
import type { LauncherValues } from "@/lib/settings";
import { showFailure, showSaved, showUpdate } from "@/components/toasts/show";
import { failureOf, isDownloadOffered, offerOf, savedLine } from "@/lib/update";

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
  return counted(count, "update");
}

export function useUpdateNotices(input: UpdateNoticesInput): void {
  const latest = useRef(input);
  const { stored, launcher, instance, modpack, packUpdate } = input;
  const { contentUpdates, onContents } = input;
  const ready = stored !== null && !launcher.holding;
  const offer = stored === null ? null : offerOf(launcher);
  const version = offer?.version ?? null;
  const offered = offer?.state.status === "offered";
  const manual = offer?.manual ?? false;
  const failure = failureOf(offer);
  const downloadable = isDownloadOffered(offer);
  const saved = savedLine(offer);

  useEffect(() => {
    latest.current = input;
  });

  useEffect(() => {
    if (stored) setWantedNotices(wantedNotices(stored));
  }, [stored]);

  useEffect(() => {
    if (!offered || version === null) return;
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
  }, [offered, version, manual]);

  useEffect(() => {
    if (failure === null) return;
    showFailure(
      failure,
      downloadable
        ? {
            label: "Download",
            onClick: () => latest.current.launcher.download(),
          }
        : undefined,
    );
  }, [failure, downloadable]);

  useEffect(() => {
    if (saved !== null) showSaved("Launcher update downloaded", saved);
  }, [saved]);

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
