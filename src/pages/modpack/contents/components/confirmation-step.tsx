import { plural, t } from "@lingui/core/macro";
import {
  Button,
  Checkbox,
  DialogDescription,
  DialogTitle,
} from "@createrington/ui";
import { IconButton } from "@/components/ui/icon-button";
import { DialogBottom, DialogTop } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";
import { Pill } from "@/components/ui/pill";
import { RowLabel } from "@/components/ui/row";
import { Check, ChevronLeft, ExternalLink } from "lucide-react";
import type { Confirmation } from "@/pages/modpack/contents/hooks/use-add-content";
import { type ContentFile, type PlannedDependency } from "@/lib/contents";
import { sizeLabel } from "@/lib/format";
import { openPage as open } from "@/components/open-page";
import { ContentIcon, PlannedFile } from "@/components/content-tiles";

function dependencyName(dependency: PlannedDependency): string {
  return dependency.project?.name ?? dependency.projectId;
}

function DependencyRow({
  dependency,
  chosen,
  onToggle,
}: {
  dependency: PlannedDependency;
  chosen: boolean;
  onToggle: (projectId: string) => void;
}) {
  const name = dependencyName(dependency);
  const icon = (
    <ContentIcon
      key={dependency.project?.iconUrl ?? ""}
      sources={[dependency.project?.iconUrl ?? null]}
      className="size-8"
    />
  );
  const title = (
    <span className="flex min-w-0 items-center gap-2 leading-[18px]">
      <span className="truncate font-medium">{name}</span>
      {dependency.project?.author && (
        <span className="text-muted-foreground shrink-0 text-xs">
          {dependency.project.author}
        </span>
      )}
    </span>
  );
  const grid =
    "group/art grid h-12 grid-cols-[1rem_2rem_minmax(0,1fr)_auto] items-center gap-3 rounded-md pr-3 pl-2";
  const line = (text: string) => (
    <span className="text-muted-foreground flex h-5 min-w-0 items-center gap-1.5 text-xs">
      <Pill tone={dependency.required ? "primary" : "neutral"}>
        {dependency.required ? t`Required` : t`Optional`}
      </Pill>
      <span className="truncate">{text}</span>
    </span>
  );

  switch (dependency.state) {
    case "install":
      return (
        <RowLabel className={grid}>
          <Checkbox
            checked={chosen}
            aria-label={t`Install ${name}`}
            onCheckedChange={() => onToggle(dependency.projectId)}
          />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(dependency.file.fileName)}
          </span>
          <span className="text-muted-foreground text-[13px] tabular-nums">
            {sizeLabel(dependency.file.size)}
          </span>
        </RowLabel>
      );
    case "present":
      return (
        <div className={grid}>
          <Check className="text-success size-4" />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(dependency.path.slice(dependency.path.indexOf("/") + 1))}
          </span>
          <Muted>{t`In modpack`}</Muted>
        </div>
      );
    case "manual": {
      const fileName = dependency.fileName;
      return (
        <div className={grid}>
          <span />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(t`${fileName}, manual download`)}
          </span>
          <Button
            variant="ghost"
            size="xs"
            aria-label={t`Open the page of ${name}`}
            onClick={() => open(dependency.pageUrl)}
          >
            <ExternalLink />
            {t`Open page`}
          </Button>
        </div>
      );
    }
    case "unfit":
      return (
        <div className={grid}>
          <span />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(t`No compatible versions`)}
          </span>
          <Muted>{t`Unavailable`}</Muted>
        </div>
      );
  }
}

export function ConfirmationStep({
  confirmation,
  blocked,
  onToggle,
  onBack,
  onInstall,
}: {
  confirmation: Confirmation;
  blocked: boolean;
  onToggle: (projectId: string) => void;
  onBack: () => void;
  onInstall: () => void;
}) {
  const { plan, chosen } = confirmation;
  const files: ContentFile[] = [plan.file];
  for (const dependency of plan.dependencies) {
    if (dependency.state === "install" && chosen.has(dependency.projectId)) {
      files.push(dependency.file);
    }
  }
  const bytes = files.reduce((sum, file) => sum + file.size, 0);
  const name = plan.project.name;
  const fileCount = files.length;
  const size = sizeLabel(bytes);
  return (
    <>
      <DialogTop>
        <IconButton
          label={t`Back to the results`}
          className="-ml-2.5 size-8 [&_svg]:size-[18px]"
          onClick={onBack}
        >
          <ChevronLeft />
        </IconButton>
        <DialogTitle className="ml-1 text-base font-semibold">
          {t`Install ${name}`}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {t`What comes along with ${name}`}
        </DialogDescription>
      </DialogTop>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        <PlannedFile project={plan.project} file={plan.file} />
        <div className="flex flex-col gap-0.5">
          <p className="text-muted-foreground mb-1.5 text-[13px]">
            {t`Select the dependencies to install with ${name}.`}
          </p>
          {plan.dependencies.map((dependency) => (
            <DependencyRow
              key={dependency.projectId}
              dependency={dependency}
              chosen={chosen.has(dependency.projectId)}
              onToggle={onToggle}
            />
          ))}
        </div>
      </div>
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {plural(fileCount, {
            one: `# file, ${size} to download`,
            other: `# files, ${size} to download`,
          })}
        </p>
        <Button variant="outline" size="sm" onClick={onBack}>
          {t`Cancel`}
        </Button>
        <Button size="sm" disabled={blocked} onClick={onInstall}>
          {t`Install`}
        </Button>
      </DialogBottom>
    </>
  );
}
