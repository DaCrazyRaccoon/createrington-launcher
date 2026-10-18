import { useState } from "react";
import {
  Badge,
  Button,
  cn,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  Skeleton,
  Tabs,
} from "@createrington/ui";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  LoaderCircle,
} from "lucide-react";
import {
  useContentDetail,
  type ContentDetail as Detail,
  type DetailTab,
} from "@/pages/modpack/contents/hooks/use-content-detail";
import {
  fileVersion,
  formatCount,
  formatDate,
  formatSize,
  releaseTypeLabel,
  SITE_LABELS,
  targetLabel,
  type ContentFile,
  type ContentKind,
  type ContentTarget,
  type DetailProject,
  type DetailSource,
  type InstalledProject,
  type ProjectDetails,
  type ProjectLinks,
  type ReleaseType,
} from "@/lib/contents";
import { openPage } from "@/lib/links";
import { formatOf, linkUrl, pictureUrl } from "@/lib/richText";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { isWebLink } from "@/lib/webLink";
import {
  DialogBottom,
  DialogTop,
  Muted,
} from "@/pages/modpack/contents/components/content-dialog";
import { ContentIcon, SitePill } from "@/components/content-tiles";
import { DialogContent } from "@/components/ui/dialog";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { Notice } from "@/components/ui/notice";
import { RichText } from "@/components/rich-text";

export interface DetailWording {
  installed: (version: string | null) => string;
  update: string;
  nothing: string;
  unfit: string;
}

export interface DetailStat {
  label: string;
  value: string;
}

interface ContentDetailProps {
  asked: DetailSource;
  project: DetailProject;
  blocked: boolean;
  readOnly?: boolean;
  held?: InstalledProject | null;
  installing: boolean;
  failure: string | null;
  refreshKey: unknown;
  wording?: DetailWording;
  versionLine?: (file: ContentFile) => string;
  fits?: (file: ContentFile) => boolean;
  leadStat?: (newest: ContentFile) => DetailStat;
  onBack?: () => void;
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}

const TABS: { id: DetailTab; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "versions", label: "Versions" },
];

const KIND_LABELS: Record<ContentKind, string> = {
  mod: "Mod",
  resourcepack: "Resource pack",
  shader: "Shader",
  modpack: "Modpack",
};

const CONTENT_WORDING: DetailWording = {
  installed: (version) => (version ? `Installed ${version}` : "Installed"),
  update: "Update",
  nothing: "No file fits this modpack.",
  unfit: "Not available",
};

function fileNameOf(file: ContentFile): string {
  return file.fileName;
}

function always(): boolean {
  return true;
}

function versionsFooter(target: ContentTarget): string {
  const label = targetLabel(target);
  return label ? `For ${label}, newest first` : "Newest first";
}

const LINKS: { key: keyof ProjectLinks; label: string }[] = [
  { key: "source", label: "Source" },
  { key: "issues", label: "Issues" },
  { key: "wiki", label: "Wiki" },
  { key: "discord", label: "Discord" },
];

const TYPE_CLASSES: Record<string, string> = {
  release: "border-success/30 bg-success/10 text-success",
  beta: "border-primary/30 bg-primary/15 text-primary",
  alpha: "border-destructive/30 bg-destructive/12 text-destructive",
};
const OTHER_TYPE_CLASSES = "border-border bg-muted text-muted-foreground";

const LOADING_ROWS = 6;
const VERSION_ROW =
  "grid h-14 grid-cols-[minmax(0,1fr)_auto_5.75rem] items-center gap-3 px-5";

function TypePill({ type }: { type: ReleaseType }) {
  return (
    <span
      className={cn(
        "shrink-0 rounded-full border px-1.5 text-[10px] leading-4 font-medium",
        TYPE_CLASSES[type] ?? OTHER_TYPE_CLASSES,
      )}
    >
      {releaseTypeLabel(type)}
    </span>
  );
}

function Installed({ children }: { children: string }) {
  return (
    <Muted>
      <Check className="text-success size-3.5" />
      {children}
    </Muted>
  );
}

function Installing() {
  return (
    <Muted>
      <LoaderCircle className="size-3.5 animate-spin" />
      Installing
    </Muted>
  );
}

function FailureStrip({
  failure,
  onDismiss,
}: {
  failure: string | null;
  onDismiss: () => void;
}) {
  if (!failure) return null;
  return (
    <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
      <Notice title={failure}>
        <Button variant="outline" size="sm" onClick={onDismiss}>
          Dismiss
        </Button>
      </Notice>
    </div>
  );
}

function ProjectAction({
  detail,
  name,
  blocked,
  readOnly,
  elsewhere,
  installing,
  wording,
  onInstall,
}: {
  detail: Detail;
  name: string;
  blocked: boolean;
  readOnly: boolean;
  elsewhere: InstalledProject | null;
  installing: boolean;
  wording: DetailWording;
  onInstall: (file: ContentFile) => void;
}) {
  if (installing) return <Installing />;
  if (elsewhere) {
    return elsewhere.custom ? (
      <Installed>{wording.installed(null)}</Installed>
    ) : (
      <Muted>In modpack</Muted>
    );
  }
  const target = detail.versions?.target ?? null;
  if (readOnly) {
    if (detail.installed === null) {
      return detail.versionsLoading ? <Skeleton className="h-8 w-20" /> : null;
    }
    const installed = detail.versions?.files.find(
      (file) => file.id === detail.installed,
    );
    return (
      <Installed>
        {wording.installed(
          installed ? fileVersion(installed, name, target) : null,
        )}
      </Installed>
    );
  }
  const newest = detail.newest;
  if (!newest) {
    if (detail.versionsLoading) return <Skeleton className="h-8 w-20" />;
    return <Muted>{wording.unfit}</Muted>;
  }
  const version = fileVersion(newest, name, target);
  if (detail.installed === newest.id) {
    return <Installed>{wording.installed(version)}</Installed>;
  }
  return (
    <Button
      variant="outline"
      size="sm"
      aria-label={`Install ${version} of ${name}`}
      disabled={blocked}
      onClick={() => onInstall(newest)}
    >
      {detail.installed === null ? "Install" : wording.update}
    </Button>
  );
}

function statsOf(details: ProjectDetails): { label: string; value: string }[] {
  const stats: { label: string; value: string }[] = [];
  if (details.downloads !== null) {
    stats.push({ label: "Downloads", value: formatCount(details.downloads) });
  }
  if (details.followers !== null) {
    stats.push({ label: "Followers", value: formatCount(details.followers) });
  }
  const updated = formatDate(details.updatedAt);
  if (updated) stats.push({ label: "Updated", value: updated });
  const created = formatDate(details.createdAt);
  if (created) stats.push({ label: "Created", value: created });
  if (details.license) stats.push({ label: "License", value: details.license });
  return stats;
}

function Overview({
  project,
  detail,
  blocked,
  readOnly,
  elsewhere,
  installing,
  failure,
  wording,
  leadStat,
  onInstall,
  onDismissFailure,
}: {
  project: DetailProject;
  detail: Detail;
  blocked: boolean;
  readOnly: boolean;
  elsewhere: InstalledProject | null;
  installing: boolean;
  failure: string | null;
  wording: DetailWording;
  leadStat?: (newest: ContentFile) => DetailStat;
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}) {
  const details = detail.details;
  const lead = leadStat && detail.newest ? [leadStat(detail.newest)] : [];
  const [picture, setPicture] = useState<number | null>(null);
  const gallery =
    details?.gallery
      .map(pictureUrl)
      .filter((picture): picture is string => picture !== null) ?? [];
  const site = project.source;
  const pageUrl = project.url && isWebLink(project.url) ? project.url : null;
  const links = details
    ? LINKS.map(({ key, label }) => ({
        label,
        url: linkUrl(details.links[key], site),
      })).filter((link) => link.url !== null)
    : [];

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        <div className="border-border bg-muted/40 flex items-start gap-3.5 rounded-lg border p-3.5">
          <ContentIcon
            key={project.iconUrl ?? ""}
            sources={[project.iconUrl]}
            className="size-14"
          />
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <span className="flex min-w-0 items-center gap-2 leading-[22px]">
              <span className="truncate text-base font-semibold">
                {project.name}
              </span>
              {project.author && (
                <span className="text-muted-foreground shrink-0 text-xs">
                  {project.author}
                </span>
              )}
            </span>
            <span className="text-muted-foreground flex items-center gap-2 text-xs leading-4">
              <SitePill site={site} />
              {KIND_LABELS[project.kind]}
            </span>
            {project.summary && (
              <p className="text-foreground/85 line-clamp-2 text-[13px] leading-[18px]">
                {project.summary}
              </p>
            )}
          </div>
          <div className="flex h-8 shrink-0 items-center">
            <ProjectAction
              detail={detail}
              name={project.name}
              blocked={blocked}
              readOnly={readOnly}
              elsewhere={elsewhere}
              installing={installing}
              wording={wording}
              onInstall={onInstall}
            />
          </div>
        </div>
        {details ? (
          <div className="flex flex-wrap gap-x-8 gap-y-2 px-0.5">
            {[...lead, ...statsOf(details)].map((stat) => (
              <div key={stat.label} className="flex flex-col gap-0.5">
                <span className="text-muted-foreground text-[11px] leading-3.5 font-semibold tracking-wider uppercase">
                  {stat.label}
                </span>
                <span className="text-sm leading-5 tabular-nums">
                  {stat.value}
                </span>
              </div>
            ))}
          </div>
        ) : detail.detailsFailure ? null : (
          <div className="flex gap-8 px-0.5">
            {Array.from({ length: 3 }, (_, index) => (
              <div key={index} className="flex flex-col gap-1.5">
                <Skeleton className="h-3 w-16" />
                <Skeleton className="h-4 w-12" />
              </div>
            ))}
          </div>
        )}
        {details && details.categories.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {details.categories.map((category) => (
              <Badge
                key={category}
                variant="outline"
                className="text-foreground/85 font-medium"
              >
                {category}
              </Badge>
            ))}
          </div>
        )}
        {gallery.length > 0 && (
          <div className="flex shrink-0 gap-2 overflow-x-auto pb-1">
            {gallery.map((source, index) => (
              <button
                key={source}
                type="button"
                aria-label={`Show picture ${index + 1} of ${gallery.length}`}
                className="bg-muted h-21 w-37.5 shrink-0 cursor-pointer overflow-hidden rounded-md"
                onClick={() => setPicture(index)}
              >
                <img
                  src={source}
                  alt=""
                  loading="lazy"
                  draggable={false}
                  className="size-full object-cover"
                />
              </button>
            ))}
          </div>
        )}
        {details ? (
          details.description ? (
            <RichText
              source={details.description}
              format={formatOf(site)}
              site={site}
              className="text-foreground/85 max-w-[70ch]"
            />
          ) : (
            <p className="text-muted-foreground">
              The project has no description.
            </p>
          )
        ) : detail.detailsFailure ? (
          <Notice title={detail.detailsFailure}>
            <Button variant="outline" size="sm" onClick={detail.retry}>
              Try again
            </Button>
          </Notice>
        ) : (
          <div className="flex max-w-[70ch] flex-col gap-2">
            <Skeleton className="h-3.5 w-full" />
            <Skeleton className="h-3.5 w-11/12" />
            <Skeleton className="h-3.5 w-4/5" />
          </div>
        )}
      </div>
      <FailureStrip failure={failure} onDismiss={onDismissFailure} />
      <DialogBottom>
        {pageUrl && (
          <Button
            variant="ghost"
            size="sm"
            className="-ml-2.5"
            onClick={() => openPage(pageUrl)}
          >
            <ExternalLink />
            Open on {SITE_LABELS[site]}
          </Button>
        )}
        <span className="flex-1" />
        {links.map((link) => (
          <Button
            key={link.label}
            variant="ghost"
            size="sm"
            className="text-muted-foreground"
            onClick={() => openPage(link.url ?? "")}
          >
            {link.label}
          </Button>
        ))}
      </DialogBottom>
      <PictureDialog pictures={gallery} shown={picture} onShow={setPicture} />
    </>
  );
}

function PictureDialog({
  pictures,
  shown,
  onShow,
}: {
  pictures: string[];
  shown: number | null;
  onShow: (index: number | null) => void;
}) {
  const [last, setLast] = useState(shown);
  if (shown !== null && shown !== last) setLast(shown);
  const index = shown ?? last;
  if (index === null || !pictures[index]) return null;
  const several = pictures.length > 1;
  const move = (step: number) =>
    onShow((index + step + pictures.length) % pictures.length);

  return (
    <Dialog
      open={shown !== null}
      onOpenChange={(open) => {
        if (!open) onShow(null);
      }}
    >
      <DialogContent
        className="flex w-auto max-w-[calc(100%-6rem)] items-center justify-center gap-0 overflow-hidden rounded-lg border-0 bg-transparent p-0 shadow-none outline-none sm:max-w-[calc(100%-6rem)]"
        onInteractOutside={keepOpenOnTitleBar}
        onKeyDown={(event) => {
          if (!several) return;
          if (event.key === "ArrowRight") move(1);
          if (event.key === "ArrowLeft") move(-1);
        }}
      >
        <DialogTitle className="sr-only">
          Picture {index + 1} of {pictures.length}
        </DialogTitle>
        <DialogDescription className="sr-only">
          A picture of the project at full size
        </DialogDescription>
        <img
          src={pictures[index]}
          alt=""
          draggable={false}
          className="block max-h-[80vh] max-w-full object-contain"
        />
        {several && (
          <>
            <Button
              variant="secondary"
              size="icon-sm"
              aria-label="Previous picture"
              className="absolute top-1/2 left-2 -translate-y-1/2"
              onClick={() => move(-1)}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="secondary"
              size="icon-sm"
              aria-label="Next picture"
              className="absolute top-1/2 right-2 -translate-y-1/2"
              onClick={() => move(1)}
            >
              <ChevronRight />
            </Button>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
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
    <div className={cn(VERSION_ROW, "border-border/60 border-b")}>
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
    </div>
  );
}

function LoadingVersions() {
  return (
    <>
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <div
          key={index}
          className={cn(VERSION_ROW, "border-border/60 border-b")}
        >
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3.5 w-32" />
            <Skeleton className="h-3 w-64" />
          </div>
          <Skeleton className="h-8 w-20" />
          <div className="flex justify-end">
            <Skeleton className="h-8 w-17" />
          </div>
        </div>
      ))}
    </>
  );
}

function Versions({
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
          <p className="text-muted-foreground px-4 py-8 text-center">
            {wording.nothing}
          </p>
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

function ChangelogDialog({
  project,
  detail,
}: {
  project: DetailProject;
  detail: Detail;
}) {
  const changelog = detail.changelog;
  if (!changelog) return null;
  const { file } = changelog;
  const version = fileVersion(
    file,
    project.name,
    detail.versions?.target ?? null,
  );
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
        if (!open) detail.closeChangelog();
      }}
    >
      <DialogContent
        className="flex max-h-[calc(100%-6rem)] flex-col gap-0 p-0 text-sm sm:max-w-160"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <DialogHeader className="border-border gap-1.5 border-b py-4 pr-12 pl-5">
          <DialogTitle className="flex flex-wrap items-center gap-2">
            {project.name} {version}
            <Badge
              variant="outline"
              className={cn(
                "font-medium",
                TYPE_CLASSES[file.releaseType] ?? OTHER_TYPE_CLASSES,
              )}
            >
              {releaseTypeLabel(file.releaseType)}
            </Badge>
            {file.id === detail.installed && (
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

export function ContentDetail({
  asked,
  project,
  blocked,
  readOnly = false,
  held = null,
  installing,
  failure,
  refreshKey,
  wording = CONTENT_WORDING,
  versionLine = fileNameOf,
  fits = always,
  leadStat,
  onBack,
  onInstall,
  onDismissFailure,
}: ContentDetailProps) {
  const detail = useContentDetail(
    asked,
    project.source,
    project.id,
    refreshKey,
    fits,
  );
  const elsewhere =
    detail.versions !== null && detail.installed === null ? held : null;
  const [chosen, setChosen] = useState<string | null>(null);
  const install = (file: ContentFile) => {
    setChosen(file.id);
    onInstall(file);
  };

  return (
    <>
      <DialogTop>
        {onBack && (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Back to the results"
            className="text-muted-foreground -ml-2.5"
            onClick={onBack}
          >
            <ChevronLeft className="size-[18px]" />
          </Button>
        )}
        <DialogTitle
          className={cn("truncate text-base font-semibold", onBack && "ml-1")}
        >
          {project.name}
        </DialogTitle>
        <DialogDescription className="sr-only">
          What {SITE_LABELS[project.source]} says about {project.name}, and its
          versions
        </DialogDescription>
        <Tabs
          value={detail.tab}
          className="contents"
          onValueChange={(next) => detail.setTab(next as DetailTab)}
        >
          <UnderlineTabsList className="ml-6 shrink-0">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {label}
              </UnderlineTab>
            ))}
          </UnderlineTabsList>
        </Tabs>
      </DialogTop>
      {detail.tab === "overview" ? (
        <Overview
          project={project}
          detail={detail}
          blocked={blocked}
          readOnly={readOnly}
          elsewhere={elsewhere}
          installing={installing}
          failure={failure}
          wording={wording}
          leadStat={leadStat}
          onInstall={install}
          onDismissFailure={onDismissFailure}
        />
      ) : (
        <Versions
          project={project}
          detail={detail}
          blocked={blocked}
          readOnly={readOnly || elsewhere !== null}
          installing={installing}
          chosen={chosen}
          failure={failure}
          wording={wording}
          versionLine={versionLine}
          fits={fits}
          onInstall={install}
          onDismissFailure={onDismissFailure}
        />
      )}
      <ChangelogDialog project={project} detail={detail} />
    </>
  );
}
