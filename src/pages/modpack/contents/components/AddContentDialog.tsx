import { useEffect, useMemo, useRef, useState } from "react";
import {
  Button,
  Checkbox,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
  Input,
  Skeleton,
  Tabs,
  TabsList,
} from "@createrington/ui";
import { DialogContent } from "@/components/ui/dialog";
import {
  SegmentTab,
  UnderlineTab,
  UnderlineTabsList,
} from "@/components/ui/tabs";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  ExternalLink,
  LoaderCircle,
  Search,
  X,
} from "lucide-react";
import {
  useAddContent,
  type AddContent,
  type Confirmation,
} from "@/pages/modpack/contents/hooks/use-add-content";
import {
  detailsOfInstance,
  formatCount,
  formatSize,
  projectKey,
  SITE_LABELS,
  targetLabel,
  type ContentFile,
  type ContentHit,
  type ContentKind,
  type ContentSite,
  type PlannedDependency,
} from "@/lib/contents";
import type { CurseforgeAccess } from "@/lib/curseforge";
import { openPage as open } from "@/lib/links";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import {
  DialogBottom as Footer,
  DialogTop as Header,
  Muted,
} from "@/pages/modpack/contents/components/content-dialog";
import { ContentIcon, PlannedFile, SiteDot } from "@/components/content-tiles";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { ContentDetail } from "@/pages/modpack/contents/components/ContentDetail";
import { ImportContentTab } from "@/pages/modpack/contents/components/ImportContentTab";
import { ManualDownloadDialog } from "@/pages/modpack/contents/components/ManualDownloadDialog";
import {
  useContentImport,
  type ContentImport,
} from "@/pages/modpack/contents/hooks/use-content-import";
import { Notice } from "@/components/ui/notice";
import {
  FiltersButton,
  SortMenu,
} from "@/pages/modpack/contents/components/SearchFilters";

export interface DroppedFiles {
  paths: string[];
  turn: number;
}

interface AddContentDialogProps {
  instance: string;
  kind: ContentKind;
  open: boolean;
  dropped: DroppedFiles | null;
  dragging: boolean;
  blocked: boolean;
  curseforge: CurseforgeAccess | null;
  contents: unknown;
  track: <T>(operation: Promise<T>) => Promise<T>;
  onInstallStart: () => void;
  onLostFailure: (message: string) => void;
  onReload: () => void;
  onClose: () => void;
  onOpenSettings: () => void;
}

const KINDS: { id: ContentKind; label: string; noun: string }[] = [
  { id: "mod", label: "Mods", noun: "mods" },
  { id: "resourcepack", label: "Resource packs", noun: "resource packs" },
  { id: "shader", label: "Shaders", noun: "shaders" },
];

const IMPORT_TAB = "import";

const SITES: ContentSite[] = ["curseforge", "modrinth"];

const LOADING_ROWS = 8;
const ROW =
  "group/art grid h-14 grid-cols-[minmax(0,1fr)_5.5rem_8.5rem] items-center";
const INTERACTIVE = "button, a, [role=menuitem]";

type RowState = "install" | "planning" | "installing" | "pack" | "installed";

function RowAction({
  hit,
  state,
  blocked,
  onInstall,
}: {
  hit: ContentHit;
  state: RowState;
  blocked: boolean;
  onInstall: (hit: ContentHit) => void;
}) {
  switch (state) {
    case "pack":
      return <Muted>In modpack</Muted>;
    case "installed":
      return (
        <Muted>
          <Check className="text-success size-3.5" />
          Installed
        </Muted>
      );
    case "installing":
      return (
        <Muted>
          <LoaderCircle className="size-3.5 animate-spin" />
          Installing
        </Muted>
      );
    case "planning":
    case "install":
      return (
        <Button
          variant="outline"
          size="sm"
          aria-label={`Install ${hit.name}`}
          disabled={blocked || state === "planning"}
          onClick={() => onInstall(hit)}
        >
          {state === "planning" && <LoaderCircle className="animate-spin" />}
          Install
        </Button>
      );
  }
}

function HitRow({
  hit,
  state,
  blocked,
  onInstall,
  onOpen,
}: {
  hit: ContentHit;
  state: RowState;
  blocked: boolean;
  onInstall: (hit: ContentHit) => void;
  onOpen: (hit: ContentHit) => void;
}) {
  return (
    <div
      role="button"
      tabIndex={0}
      aria-label={`Open the detail of ${hit.name}`}
      className={cn(
        ROW,
        "border-border/60 hover:bg-accent/40 focus-visible:outline-ring cursor-pointer border-b outline-none focus-visible:outline-2 focus-visible:-outline-offset-2",
      )}
      onClick={(event) => {
        if ((event.target as Element).closest(INTERACTIVE)) return;
        onOpen(hit);
      }}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onOpen(hit);
        }
      }}
    >
      <div className="flex min-w-0 items-center gap-3 pr-3 pl-5">
        <ContentIcon
          key={hit.iconUrl ?? ""}
          sources={[hit.iconUrl]}
          className="size-9"
        />
        <div className="flex min-w-0 flex-col">
          <span className="flex min-w-0 items-center gap-2 leading-[18px]">
            <span className="truncate font-medium">{hit.name}</span>
            {hit.author && (
              <span className="text-muted-foreground shrink-0 text-xs">
                {hit.author}
              </span>
            )}
          </span>
          <span className="text-muted-foreground h-4 truncate text-xs leading-4">
            {hit.summary}
          </span>
        </div>
      </div>
      <div className="text-muted-foreground flex items-center justify-end gap-1 pr-3 text-[13px] tabular-nums">
        <Download className="size-3.5 shrink-0" />
        {formatCount(hit.downloads)}
      </div>
      <div className="flex justify-end pr-5">
        <RowAction
          hit={hit}
          state={state}
          blocked={blocked}
          onInstall={onInstall}
        />
      </div>
    </div>
  );
}

function LoadingRows() {
  return (
    <>
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <div key={index} className={cn(ROW, "border-border/60 border-b")}>
          <div className="flex items-center gap-3 pr-3 pl-5">
            <Skeleton className="size-9 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-40" />
              <Skeleton className="h-3 w-64" />
            </div>
          </div>
          <div className="flex justify-end pr-3">
            <Skeleton className="h-3.5 w-10" />
          </div>
          <div className="flex justify-end pr-5">
            <Skeleton className="h-8 w-17" />
          </div>
        </div>
      ))}
    </>
  );
}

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
    <span className="text-muted-foreground flex h-4 min-w-0 items-center gap-1.5 text-xs">
      <span
        className={cn(
          "shrink-0 rounded-full border px-1.5 text-[10px] leading-4 font-medium",
          dependency.required
            ? "border-primary/30 bg-primary/15 text-primary"
            : "border-border bg-muted text-muted-foreground",
        )}
      >
        {dependency.required ? "Required" : "Optional"}
      </span>
      <span className="truncate">{text}</span>
    </span>
  );

  switch (dependency.state) {
    case "install":
      return (
        <label className={cn(grid, "hover:bg-accent/50 cursor-pointer")}>
          <Checkbox
            checked={chosen}
            aria-label={`Install ${name}`}
            onCheckedChange={() => onToggle(dependency.projectId)}
          />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(dependency.file.fileName)}
          </span>
          <span className="text-muted-foreground text-[13px] tabular-nums">
            {formatSize(dependency.file.size)}
          </span>
        </label>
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
          <Muted>In modpack</Muted>
        </div>
      );
    case "manual":
      return (
        <div className={grid}>
          <span />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line(`${dependency.fileName}, download it from its page`)}
          </span>
          <Button
            variant="ghost"
            size="xs"
            aria-label={`Open the page of ${name}`}
            onClick={() => open(dependency.pageUrl)}
          >
            <ExternalLink />
            Open page
          </Button>
        </div>
      );
    case "unfit":
      return (
        <div className={grid}>
          <span />
          {icon}
          <span className="flex min-w-0 flex-col">
            {title}
            {line("no file fits this modpack")}
          </span>
          <Muted>Not available</Muted>
        </div>
      );
  }
}

function ConfirmationStep({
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
  return (
    <>
      <Header>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Back to the results"
          className="text-muted-foreground -ml-2.5"
          onClick={onBack}
        >
          <ChevronLeft className="size-[18px]" />
        </Button>
        <DialogTitle className="ml-1 text-base font-semibold">
          Install {plan.project.name}
        </DialogTitle>
        <DialogDescription className="sr-only">
          What comes along with {plan.project.name}
        </DialogDescription>
      </Header>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        <PlannedFile project={plan.project} file={plan.file} />
        <div className="flex flex-col gap-0.5">
          <p className="text-muted-foreground mb-1.5 text-[13px]">
            {plan.project.name} works with these. Required ones are ticked,
            untick anything you do not want.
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
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {files.length} {files.length === 1 ? "file" : "files"},{" "}
          {formatSize(bytes)} to download
        </p>
        <Button variant="outline" size="sm" onClick={onBack}>
          Cancel
        </Button>
        <Button size="sm" disabled={blocked} onClick={onInstall}>
          Install
        </Button>
      </Footer>
    </>
  );
}

function AddContentBody({
  instance,
  kind,
  dropped,
  dragging,
  blocked,
  curseforge,
  contents,
  track,
  onInstallStart,
  onLostFailure,
  onReload,
  onClose,
  onOpenSettings,
}: Omit<AddContentDialogProps, "open">) {
  const noCurseforge = curseforge === "none";
  const importing = useContentImport(instance, track, onReload, onClose);
  const [importOpen, setImportOpen] = useState(dropped !== null);
  const handled = useRef<number | null>(null);

  useEffect(() => {
    if (!dropped || handled.current === dropped.turn) return;
    handled.current = dropped.turn;
    setImportOpen(true);
    importing.take(dropped.paths);
  }, [dropped, importing]);

  const add = useAddContent(
    instance,
    kind,
    noCurseforge ? "modrinth" : "curseforge",
    noCurseforge ? "curseforge" : null,
    track,
    onInstallStart,
    onLostFailure,
    contents,
    onReload,
  );
  return (
    <>
      <AddContentSteps
        instance={instance}
        blocked={blocked}
        noCurseforge={noCurseforge}
        add={add}
        importing={importing}
        importOpen={importOpen}
        dragging={dragging}
        onImportOpen={setImportOpen}
        onClose={onClose}
        onOpenSettings={onOpenSettings}
      />
      <ManualDownloadDialog
        instance={instance}
        plan={add.manual}
        blocked={blocked || add.installing !== null || add.planning !== null}
        onInstallElsewhere={add.installElsewhere}
        onClose={add.closeManual}
      />
    </>
  );
}

function AddContentSteps({
  instance,
  blocked,
  noCurseforge,
  add,
  importing,
  importOpen,
  dragging,
  onImportOpen,
  onClose,
  onOpenSettings,
}: {
  instance: string;
  blocked: boolean;
  noCurseforge: boolean;
  add: AddContent;
  importing: ContentImport;
  importOpen: boolean;
  dragging: boolean;
  onImportOpen: (open: boolean) => void;
  onClose: () => void;
  onOpenSettings: () => void;
}) {
  const [detailOf, setDetailOf] = useState<ContentHit | null>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const resultsKey = add.resultsKey;
  const asked = useMemo(() => detailsOfInstance(instance), [instance]);

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [resultsKey]);

  const noun = KINDS.find((kind) => kind.id === add.kind)?.noun ?? "";
  const unavailable = noCurseforge && add.site === "curseforge";
  const pagination = add.results?.pagination ?? null;
  const isFirst = add.page === 0;
  const isLast = pagination === null || add.page >= pagination.totalPages - 1;

  const header = (
    <Header>
      <DialogTitle className="text-base font-semibold">Add content</DialogTitle>
      <DialogDescription className="sr-only">
        {importOpen
          ? "Add mods, resource packs and shaders from files on this computer"
          : `Search ${SITE_LABELS[add.site]} and install content into the modpack`}
      </DialogDescription>
      <Tabs
        value={importOpen ? IMPORT_TAB : add.kind}
        className="contents"
        onValueChange={(next) => {
          onImportOpen(next === IMPORT_TAB);
          if (next !== IMPORT_TAB && next !== add.kind) {
            add.setKind(next as ContentKind);
          }
        }}
      >
        <UnderlineTabsList className="ml-7">
          {KINDS.map(({ id, label }) => (
            <UnderlineTab key={id} value={id}>
              {label}
            </UnderlineTab>
          ))}
          <UnderlineTab value={IMPORT_TAB}>Import</UnderlineTab>
        </UnderlineTabsList>
      </Tabs>
    </Header>
  );

  if (importOpen) {
    return (
      <>
        {header}
        <ImportContentTab
          importing={importing}
          dragging={dragging}
          blocked={blocked}
          onClose={onClose}
        />
      </>
    );
  }

  if (add.confirmation) {
    return (
      <ConfirmationStep
        confirmation={add.confirmation}
        blocked={blocked}
        onToggle={add.toggle}
        onBack={add.cancelConfirmation}
        onInstall={add.confirmInstall}
      />
    );
  }

  const stateOf = (hit: ContentHit): RowState => {
    const key = projectKey(hit);
    if (add.installing === key) return "installing";
    if (add.installedNow.has(key)) return "installed";
    if (hit.installed) return hit.installed.custom ? "installed" : "pack";
    if (add.planning === key) return "planning";
    return "install";
  };
  const rowBlocked =
    blocked || add.installing !== null || add.planning !== null;

  if (detailOf) {
    const key = projectKey(detailOf);
    const hit =
      add.results?.projects.find((found) => projectKey(found) === key) ??
      detailOf;
    return (
      <ContentDetail
        key={key}
        asked={asked}
        project={hit}
        held={hit.installed}
        blocked={rowBlocked}
        installing={add.installing === key || add.planning === key}
        failure={add.failure}
        refreshKey={add.installedNow}
        onBack={() => setDetailOf(null)}
        onInstall={(file) => add.installFile(hit, file)}
        onDismissFailure={add.dismissFailure}
      />
    );
  }

  const footerText = add.results
    ? `For ${targetLabel(add.results.target)}`
    : "";

  return (
    <>
      {header}
      <div className="flex shrink-0 items-center gap-3 px-5 py-3">
        <Tabs
          value={add.site}
          className="contents"
          onValueChange={(next) => add.setSite(next as ContentSite)}
        >
          <TabsList aria-label="Site" className="h-8 p-0.5">
            {SITES.map((id) => (
              <SegmentTab key={id} value={id}>
                <SiteDot site={id} />
                {SITE_LABELS[id]}
              </SegmentTab>
            ))}
          </TabsList>
        </Tabs>
        <div className="relative min-w-0 flex-1">
          <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
          <Input
            ref={searchInput}
            autoFocus
            value={add.text}
            placeholder={`Search ${noun} on ${SITE_LABELS[add.site]}`}
            aria-label={`Search ${noun} on ${SITE_LABELS[add.site]}`}
            className="h-8 pr-8 pl-8"
            disabled={unavailable}
            onChange={(event) => add.setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") add.submit();
            }}
          />
          {add.text && (
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              aria-label="Clear search"
              className="text-muted-foreground hover:text-foreground absolute top-1/2 right-1 -translate-y-1/2 hover:bg-transparent dark:hover:bg-transparent"
              onClick={() => {
                add.setText("");
                searchInput.current?.focus();
              }}
            >
              <X />
            </Button>
          )}
        </div>
        <div
          className={cn("flex items-center gap-3", unavailable && "invisible")}
        >
          <SortMenu add={add} />
          <FiltersButton add={add} />
        </div>
      </div>
      <div
        ref={list}
        className="border-border min-h-0 flex-1 overflow-y-auto border-t"
      >
        {unavailable ? (
          <div className="flex justify-center px-4 py-8">
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          </div>
        ) : add.failure ? (
          <div className="flex h-full items-center justify-center p-6">
            <Notice title={add.failure}>
              <Button variant="outline" size="sm" onClick={add.dismissFailure}>
                Dismiss
              </Button>
            </Notice>
          </div>
        ) : add.results === null ? (
          <LoadingRows />
        ) : add.results.projects.length === 0 ? (
          <p className="text-muted-foreground px-4 py-8 text-center">
            Nothing matches.
          </p>
        ) : (
          <div className={cn(add.loading && "opacity-60")}>
            {add.results.projects.map((hit) => (
              <HitRow
                key={projectKey(hit)}
                hit={hit}
                state={stateOf(hit)}
                blocked={rowBlocked || add.loading}
                onInstall={add.install}
                onOpen={setDetailOf}
              />
            ))}
          </div>
        )}
      </div>
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs">{footerText}</p>
        <Button
          variant="ghost"
          size="sm"
          disabled={isFirst || add.loading}
          onClick={() => add.goTo(add.page - 1)}
        >
          <ChevronLeft />
          Previous
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={isLast || add.loading}
          onClick={() => add.goTo(add.page + 1)}
        >
          Next
          <ChevronRight />
        </Button>
      </Footer>
    </>
  );
}

export function AddContentDialog({
  instance,
  kind,
  open,
  dropped,
  dragging,
  blocked,
  curseforge,
  contents,
  track,
  onInstallStart,
  onLostFailure,
  onReload,
  onClose,
  onOpenSettings,
}: AddContentDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent
        size="large"
        className="text-sm"
        onInteractOutside={keepOpenOnTitleBar}
        onOpenAutoFocus={(event) => event.preventDefault()}
      >
        {open && (
          <AddContentBody
            key={instance}
            instance={instance}
            kind={kind}
            dropped={dropped}
            dragging={dragging}
            blocked={blocked}
            curseforge={curseforge}
            contents={contents}
            track={track}
            onInstallStart={onInstallStart}
            onLostFailure={onLostFailure}
            onReload={onReload}
            onClose={onClose}
            onOpenSettings={onOpenSettings}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
