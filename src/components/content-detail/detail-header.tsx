import { Button, Skeleton } from "@createrington/ui";
import { t } from "@lingui/core/macro";
import type { ContentDetail as Detail } from "@/components/content-detail/use-content-detail";
import {
  fileVersion,
  kindLabel,
  type ContentFile,
  type DetailProject,
  type InstalledProject,
} from "@/lib/contents";
import { ContentIcon, SitePill } from "@/components/content-tiles";
import { InfoCard } from "@/components/ui/info-card";
import { Muted } from "@/components/ui/muted";
import type { DetailWording } from "@/components/content-detail/content-detail";
import { Installed, Installing } from "@/components/install-status";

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
      <Muted>{t`In modpack`}</Muted>
    );
  }
  const target = detail.versions?.target ?? null;
  const held = detail.versions?.files.find(
    (file) => file.id === detail.installed,
  );
  const installed = (
    <Installed>
      {wording.installed(held ? fileVersion(held, name, target) : null)}
    </Installed>
  );
  if (readOnly) {
    if (detail.installed === null) {
      return detail.versionsLoading ? <Skeleton className="h-8 w-20" /> : null;
    }
    return installed;
  }
  const newest = detail.newest;
  if (!newest) {
    if (detail.versionsLoading) return <Skeleton className="h-8 w-20" />;
    if (detail.installed !== null) return installed;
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
      aria-label={t`Install ${version} of ${name}`}
      disabled={blocked}
      onClick={() => onInstall(newest)}
    >
      {detail.installed === null ? t`Install` : wording.update}
    </Button>
  );
}

export function DetailHeader({
  project,
  detail,
  blocked,
  readOnly,
  elsewhere,
  installing,
  wording,
  onInstall,
}: {
  project: DetailProject;
  detail: Detail;
  blocked: boolean;
  readOnly: boolean;
  elsewhere: InstalledProject | null;
  installing: boolean;
  wording: DetailWording;
  onInstall: (file: ContentFile) => void;
}) {
  const site = project.source;

  return (
    <InfoCard className="flex items-start gap-3.5 p-3.5">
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
          {kindLabel(project.kind)}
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
    </InfoCard>
  );
}
