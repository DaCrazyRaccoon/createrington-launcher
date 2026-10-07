import { useEffect, useRef, type ReactNode } from "react";
import {
  Button,
  Checkbox,
  cn,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  Input,
  Skeleton,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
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
import { useAddContent, type Confirmation } from "../hooks/use-add-content";
import {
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
} from "../lib/contents";
import { openLink } from "../lib/links";
import { keepOpenOnTitleBar } from "../lib/titleBar";
import { ContentIcon, SitePill } from "./content-tiles";
import { Notice } from "./Notice";

interface AddContentDialogProps {
  instance: string;
  open: boolean;
  blocked: boolean;
  track: <T>(operation: Promise<T>) => Promise<T>;
  onInstallStart: () => void;
  onLostFailure: (message: string) => void;
  onClose: () => void;
}

const KINDS: { id: ContentKind; label: string; noun: string }[] = [
  { id: "mod", label: "Mods", noun: "mods" },
  { id: "resourcepack", label: "Resource packs", noun: "resource packs" },
  { id: "shader", label: "Shaders", noun: "shaders" },
];

const SITES: { id: ContentSite; dot: string }[] = [
  { id: "curseforge", dot: "bg-[#f16436]" },
  { id: "modrinth", dot: "bg-[#1bd96a]" },
];

const LOADING_ROWS = 8;
const ROW = "grid h-14 grid-cols-[minmax(0,1fr)_5.5rem_8.5rem] items-center";
const TAB =
  "hover:text-foreground data-[state=active]:border-primary h-full rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none";

type RowState =
  | { kind: "install" | "planning" | "installing" | "pack" | "installed" }
  | { kind: "manual"; pageUrl: string };

function Header({ children }: { children: ReactNode }) {
  return (
    <DialogHeader className="border-border h-13 shrink-0 flex-row items-center gap-0 border-b pr-12 pl-5 text-left">
      {children}
    </DialogHeader>
  );
}

function Footer({ children }: { children: ReactNode }) {
  return (
    <div className="border-border flex h-12 shrink-0 items-center gap-1 border-t py-2 pr-3 pl-5">
      {children}
    </div>
  );
}

function open(url: string) {
  openLink(url).catch(() => undefined);
}

function Muted({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground flex items-center gap-1.5 text-[13px] whitespace-nowrap">
      {children}
    </span>
  );
}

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
  switch (state.kind) {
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
    case "manual":
      return (
        <Button
          variant="outline"
          size="sm"
          aria-label={`Open the page of ${hit.name}`}
          onClick={() => open(state.pageUrl)}
        >
          Open page
        </Button>
      );
    case "planning":
    case "install":
      return (
        <Button
          variant="outline"
          size="sm"
          aria-label={`Install ${hit.name}`}
          disabled={blocked || state.kind === "planning"}
          onClick={() => onInstall(hit)}
        >
          {state.kind === "planning" && (
            <LoaderCircle className="animate-spin" />
          )}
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
}: {
  hit: ContentHit;
  state: RowState;
  blocked: boolean;
  onInstall: (hit: ContentHit) => void;
}) {
  return (
    <div className={cn(ROW, "border-border/60 border-b")}>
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
    "grid h-12 grid-cols-[1rem_2rem_minmax(0,1fr)_auto] items-center gap-3 rounded-md pr-3 pl-2";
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
        <div className="border-border bg-muted/40 flex items-center gap-3 rounded-lg border p-3">
          <ContentIcon
            key={plan.project.iconUrl ?? ""}
            sources={[plan.project.iconUrl]}
            className="size-9"
          />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="flex min-w-0 items-center gap-2 leading-[18px]">
              <span className="truncate font-medium">{plan.project.name}</span>
              {plan.project.author && (
                <span className="text-muted-foreground shrink-0 text-xs">
                  {plan.project.author}
                </span>
              )}
            </span>
            <span className="text-muted-foreground flex min-w-0 items-center gap-2 text-xs leading-4">
              <SitePill site={plan.file.source} />
              <span className="truncate">{plan.file.fileName}</span>
              <span className="shrink-0 tabular-nums">
                {formatSize(plan.file.size)}
              </span>
            </span>
          </div>
        </div>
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
  blocked,
  track,
  onInstallStart,
  onLostFailure,
}: Omit<AddContentDialogProps, "open" | "onClose">) {
  const add = useAddContent(instance, track, onInstallStart, onLostFailure);
  const searchInput = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const results = add.results;

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [results]);

  const noun = KINDS.find((kind) => kind.id === add.kind)?.noun ?? "";
  const pagination = add.results?.pagination ?? null;
  const isFirst = add.page === 0;
  const isLast = pagination === null || add.page >= pagination.totalPages - 1;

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
    if (add.installing === key) return { kind: "installing" };
    if (add.installedNow.has(key)) return { kind: "installed" };
    if (hit.installed) {
      return { kind: hit.installed.custom ? "installed" : "pack" };
    }
    const pageUrl = add.manual.get(key);
    if (pageUrl) return { kind: "manual", pageUrl };
    if (add.planning === key) return { kind: "planning" };
    return { kind: "install" };
  };
  const rowBlocked =
    blocked || add.installing !== null || add.planning !== null;
  const filters = add.results ? targetLabel(add.results.target) : "";
  const footerText = add.results
    ? `For ${filters}${add.results.pagination.total === 0 ? "" : add.text.trim() ? "" : ", most downloaded first"}`
    : "";

  return (
    <>
      <Header>
        <DialogTitle className="text-base font-semibold">
          Add content
        </DialogTitle>
        <DialogDescription className="sr-only">
          Search {SITE_LABELS[add.site]} and install content into the modpack
        </DialogDescription>
        <Tabs
          value={add.kind}
          className="contents"
          onValueChange={(next) => add.setKind(next as ContentKind)}
        >
          <TabsList className="ml-7 h-full gap-5 rounded-none bg-transparent p-0">
            {KINDS.map(({ id, label }) => (
              <TabsTrigger key={id} value={id} className={TAB}>
                {label}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      </Header>
      <div className="flex shrink-0 items-center gap-3 px-5 py-3">
        <Tabs
          value={add.site}
          className="contents"
          onValueChange={(next) => add.setSite(next as ContentSite)}
        >
          <TabsList aria-label="Site" className="h-8 p-0.5">
            {SITES.map(({ id, dot }) => (
              <TabsTrigger
                key={id}
                value={id}
                className="h-7 gap-1.5 px-2.5 text-[13px]"
              >
                <span className={cn("size-2 rounded-full", dot)} />
                {SITE_LABELS[id]}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <div className="relative flex-1">
          <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
          <Input
            ref={searchInput}
            autoFocus
            value={add.text}
            placeholder={`Search ${noun} on ${SITE_LABELS[add.site]}`}
            aria-label={`Search ${noun} on ${SITE_LABELS[add.site]}`}
            className="h-8 pr-8 pl-8"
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
      </div>
      <div
        ref={list}
        className="border-border min-h-0 flex-1 overflow-y-auto border-t"
      >
        {add.failure ? (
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
  open,
  blocked,
  track,
  onInstallStart,
  onLostFailure,
  onClose,
}: AddContentDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent
        className="flex h-[clamp(37.5rem,80vh,52rem)] max-h-[calc(100%-3rem)] w-[clamp(47.5rem,70vw,68rem)] flex-col gap-0 p-0 text-sm outline-none sm:max-w-[calc(100%-2rem)]"
        onInteractOutside={keepOpenOnTitleBar}
        onOpenAutoFocus={(event) => event.preventDefault()}
      >
        {open && (
          <AddContentBody
            key={instance}
            instance={instance}
            blocked={blocked}
            track={track}
            onInstallStart={onInstallStart}
            onLostFailure={onLostFailure}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
