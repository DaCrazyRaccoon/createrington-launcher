import { Button, Skeleton } from "@createrington/ui";
import { plural, t } from "@lingui/core/macro";
import type { ContentDetail as Detail } from "@/components/content-detail/use-content-detail";
import {
  fileVersion,
  formatCount,
  formatDate,
  releaseTypeLabel,
  releaseTypeTone,
  targetLabel,
  type ContentFile,
  type ContentTarget,
  type DetailProject,
  type ReleaseType,
} from "@/lib/contents";
import { sizeLabel } from "@/lib/format";
import { EmptyState } from "@/components/ui/empty-state";
import { ListRow } from "@/components/ui/list-row";
import { Muted } from "@/components/ui/muted";
import { Notice } from "@/components/ui/notice";
import { Pill } from "@/components/ui/pill";
import type { DetailWording } from "@/components/content-detail/content-detail";
import { FailureStrip } from "@/components/content-detail/failure-strip";
import { Installed, Installing } from "@/components/install-status";
import { PagingFooter } from "@/components/paging-footer";

const LOADING_ROWS = 6;
const VERSION_ROW = "grid-cols-[minmax(0,1fr)_auto_5.75rem] gap-3 px-5";

function versionsFooter(target: ContentTarget): string {
  const label = targetLabel(target);
  return label ? t`For ${label}, newest first` : t`Newest first`;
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
  const parts = [sizeLabel(file.size)];
  if (date) parts.push(date);
  const downloads = file.downloads;
  if (downloads !== null) {
    const shown = formatCount(downloads);
    parts.push(
      plural(downloads, {
        one: `${shown} download`,
        other: `${shown} downloads`,
      }),
    );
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
        aria-label={t`Changelog of ${version}`}
        onClick={() => onChangelog(file)}
      >
        {t`Changelog`}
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
            aria-label={t`Install ${version}`}
            disabled={blocked}
            onClick={() => onInstall(file)}
          >
            {t`Install`}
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
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}) {
  const versions = detail.versions;
  return (
    <>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {detail.versionsFailure ? (
          <div className="flex h-full items-center justify-center p-6">
            <Notice title={detail.versionsFailure}>
              <Button variant="outline" size="sm" onClick={detail.retry}>
                {t`Try again`}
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
              fits={!versions.unfit.includes(file.id)}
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
      <PagingFooter
        note={versions ? versionsFooter(versions.target) : ""}
        page={detail.page}
        pages={versions?.pagination.totalPages ?? null}
        disabled={detail.versionsLoading}
        onGoTo={detail.goTo}
      />
    </>
  );
}
