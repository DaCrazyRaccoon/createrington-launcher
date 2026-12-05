import { plural, t } from "@lingui/core/macro";
import { useEffect, useRef } from "react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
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
      title: t`Launcher update available`,
      description: t`Version ${version}`,
      sentence: t`Version ${version} of the launcher is available.`,
      action: {
        label: manual
          ? t({
              message: "Download",
              comment: "Button: downloads the launcher's update",
            })
          : t({
              message: "Update",
              comment: "Button: installs the launcher's update",
            }),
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
            label: t({
              message: "Download",
              comment: "Button: downloads the launcher's update",
            }),
            onClick: () => latest.current.launcher.download(),
          }
        : undefined,
    );
  }, [failure, downloadable]);

  useEffect(() => {
    if (saved !== null) showSaved(t`Launcher update downloaded`, saved);
  }, [saved]);

  useEffect(() => {
    if (!ready || packUpdate === null) return;
    showUpdate({
      key: `pack:${instance}:${packUpdate}`,
      title: t`Modpack update available`,
      description: t({
        message: `${modpack} ${packUpdate}`,
        comment: "A modpack's name and the version it can update to",
      }),
      sentence: t`${modpack} ${packUpdate} is available.`,
      action: {
        label: t({
          message: "Update",
          comment: "Button: updates the modpack",
        }),
        onClick: () => latest.current.onUpdatePack(),
      },
    });
  }, [ready, instance, modpack, packUpdate]);

  useEffect(() => {
    if (!ready || contentUpdates === 0 || onContents) return;
    showUpdate({
      key: `content:${instance}`,
      title: t`Content updates available`,
      description: plural(contentUpdates, {
        one: `# update for ${modpack}`,
        other: `# updates for ${modpack}`,
      }),
      sentence: plural(contentUpdates, {
        one: `${modpack} has # content update.`,
        other: `${modpack} has # content updates.`,
      }),
      action: {
        label: t({
          message: "View",
          comment: "Button: opens the instance's content updates",
        }),
        onClick: () => latest.current.onOpenContents(),
      },
    });
  }, [ready, instance, modpack, contentUpdates, onContents]);
}
