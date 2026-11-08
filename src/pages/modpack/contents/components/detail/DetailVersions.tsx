import { Button, Skeleton } from "@createrington/ui";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { ContentDetail as Detail } from "@/pages/modpack/contents/hooks/use-content-detail";
import {
  fileVersion,
  formatCount,
  formatDate,
  formatSize,
  releaseTypeLabel,
  releaseTypeTone,
  targetLabel,
  type ContentFile,
  type ContentTarget,
  type DetailProject,
  type ReleaseType,
} from "@/lib/contents";
import { DialogBottom } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { ListRow } from "@/components/ui/list-row";
import { Muted } from "@/components/ui/muted";
import { Notice } from "@/components/ui/notice";
import { Pill } from "@/components/ui/pill";
import type { DetailWording } from "@/pages/modpack/contents/components/ContentDetail";
import {
  FailureStrip,
  Installed,
  Installing,
} from "@/pages/modpack/contents/components/detail/DetailStatus";

const LOADING_ROWS = 6;
const VERSION_ROW = "grid-cols-[minmax(0,1fr)_auto_5.75rem] gap-3 px-5";

function versionsFooter(target: ContentTarget): string {
  const label = targetLabel(target);
  return label ? `For ${label}, newest first` : "Newest first";
}

function TypePill({ type }: { type: ReleaseType }) {
  return <Pill tone={releaseTypeTone(type)}>{releaseTypeLabel(type)}</Pill>;
}

function VersionRow({
  file,
  version,
  line,
  installed,
  fits,
  blocked,
  readOnly,
  installing,
  wording,
  onChangelog,
  onInstall,
}: {
  file: ContentFile;
  version: string;
  line: string;
  installed: boolean;
  fits: boolean;
  blocked: boolean;
  readOnly: boolean;
  installing: boolean;
  wording: DetailWording;
  onChangelog: (file: ContentFile) => void;
  onInstall: (file: ContentFile) => void;
}) {
  const date = formatDate(file.publishedAt);
  const parts = [formatSize(file.size)];
  if (date) parts.push(date);
  if (file.downloads !== null) {
    parts.push(`${formatCount(file.downloads)} downloads`);
  }
  return (
    <ListRow className={VERSION_ROW}>
      <div className="flex min-w-0 flex-col justify-center gap-0.5">
        <span className="flex min-w-0 items-center gap-2 leading-[18px]">
          <span className="truncate font-medium">{version}</span>
          <TypePill type={file.releaseType} />
        </span>
        <span className="text-muted-foreground flex min-w-0 items-center gap-1.5 text-xs leading-4 whitespace-nowrap">
          <span className="truncate">{line}</span>
          {parts.map((part) => (
            <span key={part} className="flex shrink-0 gap-1.5">
              <span aria-hidden="true">·</span>
              <span className="tabular-nums">{part}</span>
            </span>
          ))}
        </span>
      </div>
      <Button
        variant="ghost"
        size="sm"
        className="text-muted-foreground"
        aria-label={`Changelog of ${version}`}
        onClick={() => onChangelog(file)}
      >
        Changelog
      </Button>
      <div className="flex justify-end">
        {installing ? (
          <Installing />
        ) : installed ? (
          <Installed>{wording.installed(null)}</Installed>
        ) : readOnly ? null : !fits ? (
          <Muted>{wording.unfit}</Muted>
        ) : (
          <Button
            variant="outline"
            size="sm"
            aria-label={`Install ${version}`}
            disabled={blocked}
            onClick={() => onInstall(file)}
          >
            Install
          </Button>
        )}
      </div>
    </ListRow>
  );
}

function LoadingVersions() {
  return (
    <>
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <ListRow key={index} className={VERSION_ROW}>
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3.5 w-32" />
            <Skeleton className="h-3 w-64" />
          </div>
          <Skeleton className="h-8 w-20" />
          <div className="flex justify-end">
            <Skeleton className="h-8 w-17" />
          </div>
        </ListRow>
      ))}
    </>
  );
}

export function DetailVersions({
  project,
  detail,
  blocked,
  readOnly,
  installing,
  chosen,
  failure,
  wording,
  versionLine,
  fits,
  onInstall,
  onDismissFailure,
}: {
  project: DetailProject;
  detail: Detail;
  blocked: boolean;
  readOnly: boolean;
  installing: boolean;
  chosen: string | null;
  failure: string | null;
  wording: DetailWording;
  versionLine: (file: ContentFile) => string;
  fits: (file: ContentFile) => boolean;
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}) {
  const versions = detail.versions;
  const pagination = versions?.pagination ?? null;
  const isFirst = detail.page === 0;
  const isLast =
    pagination === null || detail.page >= pagination.totalPages - 1;
  return (
    <>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {detail.versionsFailure ? (
          <div className="flex h-full items-center justify-center p-6">
            <Notice title={detail.versionsFailure}>
              <Button variant="outline" size="sm" onClick={detail.retry}>
                Try again
              </Button>
            </Notice>
          </div>
        ) : versions === null ? (
          <LoadingVersions />
        ) : versions.files.length === 0 ? (
          <EmptyState>{wording.nothing}</EmptyState>
        ) : (
          versions.files.map((file) => (
            <VersionRow
              key={file.id}
              file={file}
              version={fileVersion(file, project.name, versions.target)}
              line={versionLine(file)}
              installed={file.id === detail.installed}
              fits={fits(file)}
              blocked={blocked || installing}
              readOnly={readOnly}
              installing={installing && file.id === chosen}
              wording={wording}
              onChangelog={detail.openChangelog}
              onInstall={onInstall}
            />
          ))
        )}
      </div>
      <FailureStrip failure={failure} onDismiss={onDismissFailure} />
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs">
          {versions ? versionsFooter(versions.target) : ""}
        </p>
        <Button
          variant="ghost"
          size="sm"
          disabled={isFirst || detail.versionsLoading}
          onClick={() => detail.goTo(detail.page - 1)}
        >
          <ChevronLeft />
          Previous
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={isLast || detail.versionsLoading}
          onClick={() => detail.goTo(detail.page + 1)}
        >
          Next
          <ChevronRight />
        </Button>
      </DialogBottom>
    </>
  );
}
