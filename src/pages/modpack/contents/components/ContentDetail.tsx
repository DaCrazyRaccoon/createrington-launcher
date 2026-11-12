import { useState } from "react";
import {
  Button,
  cn,
  DialogDescription,
  DialogTitle,
  Skeleton,
  Tabs,
} from "@createrington/ui";
import { ChevronLeft, ExternalLink } from "lucide-react";
import {
  useContentDetail,
  type ContentDetail as Detail,
  type DetailTab,
} from "@/pages/modpack/contents/hooks/use-content-detail";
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
} from "@/lib/contents";
import type { ReleaseLevel } from "@/lib/settings";
import { openPage } from "@/lib/links";
import { linkUrl } from "@/lib/richText";
import { isWebLink } from "@/lib/webLink";
import { Caption } from "@/components/ui/caption";
import { DialogBottom, DialogTop } from "@/components/ui/dialog";
import { Pill } from "@/components/ui/pill";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { VersionChangelogDialog } from "@/pages/modpack/components/VersionChangelogDialog";
import { DetailDescription } from "@/pages/modpack/contents/components/detail/DetailDescription";
import { DetailGallery } from "@/pages/modpack/contents/components/detail/DetailGallery";
import { DetailHeader } from "@/pages/modpack/contents/components/detail/DetailHeader";
import { FailureStrip } from "@/pages/modpack/contents/components/detail/DetailStatus";
import { DetailVersions } from "@/pages/modpack/contents/components/detail/DetailVersions";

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
  releases?: ReleaseLevel;
  leadStat?: (newest: ContentFile) => DetailStat;
  onBack?: () => void;
  onInstall: (file: ContentFile) => void;
  onDismissFailure: () => void;
}

const TABS: { id: DetailTab; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "versions", label: "Versions" },
];

const CONTENT_WORDING: DetailWording = {
  installed: (version) => (version ? `Installed ${version}` : "Installed"),
  update: "Update",
  nothing: "No file fits this instance.",
  unfit: "Not available",
};

function fileNameOf(file: ContentFile): string {
  return file.fileName;
}

function everyFileFits(): boolean {
  return true;
}

const LINKS: { key: keyof ProjectLinks; label: string }[] = [
  { key: "source", label: "Source" },
  { key: "issues", label: "Issues" },
  { key: "wiki", label: "Wiki" },
  { key: "discord", label: "Discord" },
];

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
            Open on {siteLabel(site)}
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
  wording = CONTENT_WORDING,
  versionLine = fileNameOf,
  fits = everyFileFits,
  releases = "alpha",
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
    releases,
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
          What {siteLabel(project.source)} says about {project.name}, and its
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
          fits={fits}
          onInstall={install}
          onDismissFailure={onDismissFailure}
        />
      )}
      <ChangelogDialog project={project} detail={detail} />
    </>
  );
}
