import { Badge, cn } from "@createrington/ui";
import launcherIcon from "../../src-tauri/icons/icon.png";
import {
  STATUS_LABELS,
  type DownloadKind,
  type DownloadStatus,
} from "@/lib/downloads";
import { ContentIcon } from "@/components/content-tiles";

const STATUS_CLASSES: Record<DownloadStatus, string> = {
  completed: "border-success/30 bg-success/10 text-success",
  cancelled: "border-input text-muted-foreground bg-white/6",
  failed: "border-destructive/35 bg-destructive/10 text-destructive",
  interrupted: "border-primary/30 bg-primary/15 text-primary",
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
    <Badge variant="outline" className={cn("shrink-0", STATUS_CLASSES[status])}>
      {STATUS_LABELS[status]}
    </Badge>
  );
}
