import {
  Badge,
  cn,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  Skeleton,
} from "@createrington/ui";
import type { Changelog } from "@/pages/modpack/hooks/use-version-changelog";
import {
  formatDate,
  formatSize,
  releaseTypeClasses,
  releaseTypeLabel,
} from "@/lib/contents";
import { formatOf } from "@/lib/richText";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { DialogContent } from "@/components/ui/dialog";
import { RichText } from "@/components/rich-text";

interface VersionChangelogDialogProps {
  name: string;
  version: string;
  installed: boolean;
  changelog: Changelog;
  onClose: () => void;
}

export function VersionChangelogDialog({
  name,
  version,
  installed,
  changelog,
  onClose,
}: VersionChangelogDialogProps) {
  const { file } = changelog;
  const date = formatDate(file.publishedAt);
  const subtitle = [
    date ? `Released ${date}` : null,
    file.fileName,
    formatSize(file.size),
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        size="reading"
        className="text-sm sm:max-w-160"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <DialogHeader className="border-border gap-1.5 border-b py-4 pr-12 pl-5">
          <DialogTitle className="flex flex-wrap items-center gap-2">
            {name} {version}
            <Badge
              variant="outline"
              className={cn(
                "font-medium",
                releaseTypeClasses(file.releaseType),
              )}
            >
              {releaseTypeLabel(file.releaseType)}
            </Badge>
            {installed && (
              <Badge variant="outline" className="text-muted-foreground">
                Installed
              </Badge>
            )}
          </DialogTitle>
          <DialogDescription className="truncate">{subtitle}</DialogDescription>
        </DialogHeader>
        <div className="flex min-h-0 flex-col overflow-y-auto px-5 pt-4 pb-5">
          {changelog.loading ? (
            <div className="flex max-w-[70ch] flex-col gap-2">
              <Skeleton className="h-3.5 w-full" />
              <Skeleton className="h-3.5 w-10/12" />
              <Skeleton className="h-3.5 w-3/5" />
            </div>
          ) : changelog.failure ? (
            <p className="text-destructive">{changelog.failure}</p>
          ) : changelog.text ? (
            <RichText
              source={changelog.text}
              format={formatOf(file.source)}
              site={file.source}
              className="text-foreground/85 max-w-[70ch]"
            />
          ) : (
            <p className="text-muted-foreground">
              The author wrote no changelog for this version.
            </p>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
