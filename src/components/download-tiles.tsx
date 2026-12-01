import { i18n } from "@lingui/core";
import launcherIcon from "../../src-tauri/icons/icon.png";
import {
  STATUS_LABELS,
  type DownloadKind,
  type DownloadStatus,
} from "@/lib/downloads";
import { ContentIcon } from "@/components/content-tiles";
import { Pill, type PillTone } from "@/components/ui/pill";

const STATUS_TONES: Record<DownloadStatus, PillTone> = {
  completed: "success",
  cancelled: "neutral",
  failed: "destructive",
  interrupted: "primary",
};

interface DownloadIconProps {
  kind: DownloadKind;
  iconUrl: string | null;
  className?: string;
}

export function DownloadIcon({ kind, iconUrl, className }: DownloadIconProps) {
  const sources = kind === "modpack" ? [iconUrl, launcherIcon] : [iconUrl];
  return (
    <ContentIcon
      key={sources.join(" ")}
      sources={sources}
      className={className}
    />
  );
}

export function StatusBadge({ status }: { status: DownloadStatus }) {
  return (
    <Pill tone={STATUS_TONES[status]}>{i18n._(STATUS_LABELS[status])}</Pill>
  );
}
