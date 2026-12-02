import { useState } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  Button,
  cn,
  DialogDescription,
  DialogTitle,
  Skeleton,
} from "@createrington/ui";
import { ChevronLeft, ExternalLink } from "lucide-react";
import {
  useContentDetail,
  type ContentDetail as Detail,
  type DetailTab,
} from "@/components/content-detail/use-content-detail";
import {
  fileVersion,
  formatCount,
  formatDate,
  siteLabel,
  type ContentFile,
  type DetailProject,
  type DetailSource,
  type InstalledProject,
  type ProjectDetails,
  type ProjectLinks,
  type ProjectSource,
} from "@/lib/contents";
import { openPage } from "@/components/open-page";
import { linkUrl } from "@/lib/rich-text";
import { isWebLink } from "@/lib/web-link";
import { IconButton } from "@/components/ui/icon-button";
import { Caption } from "@/components/ui/caption";
import { DialogBottom, DialogTop } from "@/components/ui/dialog";
import { Pill } from "@/components/ui/pill";
import { Tabs, UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { VersionChangelogDialog } from "@/components/version-changelog-dialog";
import { DetailDescription } from "@/components/content-detail/detail-description";
import { DetailGallery } from "@/components/content-detail/detail-gallery";
import { DetailHeader } from "@/components/content-detail/detail-header";
import { FailureStrip } from "@/components/content-detail/failure-strip";
import { DetailVersions } from "@/components/content-detail/detail-versions";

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
  leadStat?: (newest: ContentFile) => DetailStat;
  onBack?: () => void;
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}

const TABS: { id: DetailTab; label: MessageDescriptor }[] = [
  { id: "overview", label: msg`Overview` },
  { id: "versions", label: msg`Versions` },
];

function contentWording(): DetailWording {
  return {
    installed: (version) =>
      version
        ? t({ message: `Installed ${version}`, comment: "Install status" })
        : t({ message: "Installed", comment: "Install status" }),
    update: t({
      message: "Update",
      comment: "Button: installs the newest version",
    }),
    nothing: t`No compatible versions`,
    unfit: t({
      message: "Unavailable",
      context: "Version",
      comment: "A version that cannot be installed in this instance",
    }),
  };
}

function fileNameOf(file: ContentFile): string {
  return file.fileName;
}

function linksOf(
  details: ProjectDetails,
  site: ProjectSource,
): { label: string; url: string | null }[] {
  const links: { key: keyof ProjectLinks; label: string }[] = [
    { key: "source", label: t({ message: "Source", comment: "Source code" }) },
    { key: "issues", label: t`Issues` },
    { key: "wiki", label: t`Wiki` },
    { key: "discord", label: "Discord" },
  ];
  return links
    .map(({ key, label }) => ({
      label,
      url: linkUrl(details.links[key], site),
    }))
    .filter((link) => link.url !== null);
}

function statsOf(details: ProjectDetails): { label: string; value: string }[] {
  const stats: { label: string; value: string }[] = [];
  if (details.downloads !== null) {
    stats.push({
      label: t({ message: "Downloads", context: "Project stat" }),
      value: formatCount(details.downloads),
    });
  }
  if (details.followers !== null) {
    stats.push({ label: t`Followers`, value: formatCount(details.followers) });
  }
  const updated = formatDate(details.updatedAt);
  if (updated) {
    stats.push({
      label: t({ message: "Updated", context: "Project stat" }),
      value: updated,
    });
  }
  const created = formatDate(details.createdAt);
  if (created) stats.push({ label: t`Created`, value: created });
  if (details.license) {
    stats.push({ label: t`License`, value: details.license });
  }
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
  const site = project.source;
  const siteName = siteLabel(site);
  const pageUrl = project.url && isWebLink(project.url) ? project.url : null;
  const links = details ? linksOf(details, site) : [];

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        <DetailHeader
          project={project}
          detail={detail}
          blocked={blocked}
          readOnly={readOnly}
          elsewhere={elsewhere}
          installing={installing}
          wording={wording}
          onInstall={onInstall}
        />
        {details ? (
          <div className="flex flex-wrap gap-x-8 gap-y-2 px-0.5">
            {[...lead, ...statsOf(details)].map((stat) => (
              <div key={stat.label} className="flex flex-col gap-0.5">
                <Caption as="span" className="text-[11px] leading-3.5">
                  {stat.label}
                </Caption>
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
              <Pill key={category} tone="neutral">
                {category}
              </Pill>
            ))}
          </div>
        )}
        <DetailGallery details={details} />
        <DetailDescription detail={detail} site={site} />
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
            {t`Open on ${siteName}`}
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
  const version = fileVersion(
    changelog.file,
    project.name,
    detail.versions?.target ?? null,
  );
  return (
    <VersionChangelogDialog
      name={project.name}
      version={version}
      installed={changelog.file.id === detail.installed}
      changelog={changelog}
      onClose={detail.closeChangelog}
    />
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
  wording = contentWording(),
  versionLine = fileNameOf,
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
  );
  const elsewhere =
    detail.versions !== null && detail.installed === null ? held : null;
  const [chosen, setChosen] = useState<string | null>(null);
  const site = siteLabel(project.source);
  const name = project.name;
  const install = (file: ContentFile) => {
    setChosen(file.id);
    onInstall(file);
  };

  return (
    <>
      <DialogTop>
        {onBack && (
          <IconButton
            label={t`Back to the results`}
            className="-ml-2.5 size-8 [&_svg]:size-[18px]"
            onClick={onBack}
          >
            <ChevronLeft />
          </IconButton>
        )}
        <DialogTitle
          className={cn("truncate text-base font-semibold", onBack && "ml-1")}
        >
          {project.name}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {t`What ${site} says about ${name}, and its versions`}
        </DialogDescription>
        <Tabs
          value={detail.tab}
          className="contents"
          onValueChange={detail.setTab}
        >
          <UnderlineTabsList className="ml-6 shrink-0">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {i18n._(label)}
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
        <DetailVersions
          project={project}
          detail={detail}
          blocked={blocked}
          readOnly={readOnly || elsewhere !== null}
          installing={installing}
          chosen={chosen}
          failure={failure}
          wording={wording}
          versionLine={versionLine}
          onInstall={install}
          onDismissFailure={onDismissFailure}
        />
      )}
      <ChangelogDialog project={project} detail={detail} />
    </>
  );
}
