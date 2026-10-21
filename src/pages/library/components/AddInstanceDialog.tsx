import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Button,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
  Input,
  Skeleton,
  Tabs,
  TabsList,
} from "@createrington/ui";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  ExternalLink,
  FileUp,
  LoaderCircle,
  Search,
  X,
} from "lucide-react";
import type { Membership } from "@/lib/auth";
import {
  CURSEFORGE_NEEDS_KEY,
  CURSEFORGE_UNAVAILABLE,
  type CurseforgeAccess,
} from "@/lib/curseforge";
import { openApplyPage } from "@/lib/launcher";
import {
  fileVersion,
  formatCount,
  LOADER_LABELS,
  projectKey,
  SITE_LABELS,
  type ContentFile,
} from "@/lib/contents";
import { LOADER_KINDS } from "@/lib/custom";
import { isFailure } from "@/lib/failure";
import type { LoaderKind } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import { gameLine } from "@/lib/library";
import {
  detailsOfPacks,
  packFits,
  packGameLine,
  packVersionLine,
  type PackHit,
} from "@/lib/modpacks";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { ContentIcon, PackageTile, SiteDot } from "@/components/content-tiles";
import { DialogContent } from "@/components/ui/dialog";
import { Hint } from "@/components/ui/hint";
import { Notice } from "@/components/ui/notice";
import {
  SegmentTab,
  UnderlineTab,
  UnderlineTabsList,
} from "@/components/ui/tabs";
import {
  ContentDetail,
  type DetailWording,
} from "@/pages/modpack/contents/components/ContentDetail";
import {
  DialogBottom as Footer,
  DialogTop as Header,
  Muted,
} from "@/pages/modpack/contents/components/content-dialog";
import {
  Choice,
  Field,
  FiltersButton,
  SortMenu,
} from "@/pages/modpack/contents/components/SearchFilters";
import type { FeaturedEntry } from "@/pages/library/hooks/use-library";
import {
  useAddInstance,
  type AddInstance,
  type PackSite,
} from "@/pages/library/hooks/use-add-instance";
import {
  useCustomInstance,
  type CustomInstance,
} from "@/pages/library/hooks/use-custom-instance";
import {
  usePackFile,
  type PackFile,
} from "@/pages/library/hooks/use-pack-file";

interface AddInstanceDialogProps {
  open: boolean;
  featured: FeaturedEntry[] | null;
  featuredFailed: boolean;
  membership: Membership;
  curseforge: CurseforgeAccess | null;
  onInstallPack: (slug: string) => Promise<void>;
  onCreated: (instance: Instance) => Promise<void>;
  onClose: () => void;
  onOpenSettings: () => void;
}

type AddTab = "modpacks" | "import" | "custom";

interface FeaturedFailure {
  slug: string;
  message: string;
}

const TABS: { id: AddTab; label: string }[] = [
  { id: "modpacks", label: "Modpacks" },
  { id: "import", label: "Import" },
  { id: "custom", label: "Custom" },
];

const NO_LOADER = "none";

const LOADERS: { id: string; label: string }[] = [
  { id: NO_LOADER, label: "None" },
  ...LOADER_KINDS.map((kind) => ({ id: kind, label: LOADER_LABELS[kind] })),
];

const SITES: { id: PackSite; label: string }[] = [
  { id: "curseforge", label: SITE_LABELS.curseforge },
  { id: "modrinth", label: SITE_LABELS.modrinth },
  { id: "createrington", label: "Createrington" },
];

const PACK_WORDING: DetailWording = {
  installed: () => "In library",
  update: "Install",
  nothing: "No version of this modpack is listed.",
  unfit: "Not supported",
};

const LOADING_ROWS = 7;
const ROW =
  "group/art grid h-14 grid-cols-[minmax(0,1fr)_7.5rem_8.5rem] items-center";
const INTERACTIVE = "button, a, [role=menuitem]";
const NOTE =
  "NeoForge, Forge, Fabric and Quilt modpacks, Minecraft 1.19 and newer";
const UNAVAILABLE = "The Createrington modpacks cannot be loaded right now";
const MEMBERS_ONLY = "The Createrington modpacks are for members.";
const BANNED = "This player is banned from Createrington.";
const INSTALL_FAILED = "The modpack could not be installed.";
const VERSIONS_FAILED = "The versions could not be loaded.";
const UNAVAILABLE_TAB = "cursor-default opacity-50 hover:text-current";

function siteLabel(site: PackSite): string {
  return SITES.find((known) => known.id === site)?.label ?? "";
}

function PackSiteDot({ site }: { site: PackSite }) {
  if (site === "createrington") {
    return (
      <span
        aria-hidden="true"
        className="bg-primary size-2 shrink-0 rounded-full"
      />
    );
  }
  return <SiteDot site={site} />;
}

function InLibrary() {
  return (
    <Muted>
      <Check className="text-success size-3.5" />
      In library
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

function PackRow({
  iconUrl,
  name,
  author,
  summary,
  middle,
  action,
  onOpen,
}: {
  iconUrl: string | null;
  name: string;
  author: string | null;
  summary: ReactNode;
  middle: ReactNode;
  action: ReactNode;
  onOpen?: () => void;
}) {
  const opens = onOpen !== undefined;
  return (
    <div
      role={opens ? "button" : undefined}
      tabIndex={opens ? 0 : undefined}
      aria-label={opens ? `Open the detail of ${name}` : undefined}
      className={cn(
        ROW,
        "border-border/60 border-b outline-none",
        opens &&
          "hover:bg-accent/40 focus-visible:outline-ring cursor-pointer focus-visible:outline-2 focus-visible:-outline-offset-2",
      )}
      onClick={(event) => {
        if ((event.target as Element).closest(INTERACTIVE)) return;
        onOpen?.();
      }}
      onKeyDown={(event) => {
        if (!opens || event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onOpen();
        }
      }}
    >
      <div className="flex min-w-0 items-center gap-3 pr-3 pl-5">
        <ContentIcon
          key={iconUrl ?? ""}
          sources={[iconUrl]}
          className="size-9"
        />
        <div className="flex min-w-0 flex-col">
          <span className="flex min-w-0 items-center gap-2 leading-[18px]">
            <span className="truncate font-medium">{name}</span>
            {author && (
              <span className="text-muted-foreground shrink-0 text-xs">
                {author}
              </span>
            )}
          </span>
          <span className="text-muted-foreground h-4 truncate text-xs leading-4">
            {summary}
          </span>
        </div>
      </div>
      <div className="text-muted-foreground flex items-center justify-end gap-1 pr-3 text-[13px] whitespace-nowrap tabular-nums">
        {middle}
      </div>
      <div className="flex justify-end pr-5">{action}</div>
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

function MembersOnly({ membership }: { membership: Membership }) {
  return (
    <div className="text-muted-foreground flex flex-col items-center gap-3 px-4 py-8 text-center">
      <p>{membership === "banned" ? BANNED : MEMBERS_ONLY}</p>
      {membership === "not-a-member" && (
        <Button
          variant="outline"
          size="sm"
          className="mb-1"
          onClick={() => openApplyPage().catch(() => undefined)}
        >
          Apply to join
          <ExternalLink />
        </Button>
      )}
    </div>
  );
}

function FeaturedRows({
  featured,
  failed,
  membership,
  search,
  creating,
  failure,
  onInstall,
}: {
  featured: FeaturedEntry[] | null;
  failed: boolean;
  membership: Membership;
  search: string;
  creating: string | null;
  failure: { slug: string; message: string } | null;
  onInstall: (slug: string) => void;
}) {
  if (membership === "not-a-member" || membership === "banned") {
    return <MembersOnly membership={membership} />;
  }
  if (failed) {
    return (
      <p className="text-muted-foreground px-4 py-8 text-center">
        {UNAVAILABLE}
      </p>
    );
  }
  if (featured === null) return <LoadingRows />;
  const wanted = search.trim().toLocaleLowerCase();
  const shown = featured.filter(
    (pack) => wanted === "" || pack.name.toLocaleLowerCase().includes(wanted),
  );
  if (shown.length === 0) {
    return (
      <p className="text-muted-foreground px-4 py-8 text-center">
        Nothing matches.
      </p>
    );
  }
  return (
    <>
      {shown.map((pack) => (
        <PackRow
          key={pack.slug}
          iconUrl={pack.iconUrl}
          name={pack.name}
          author={null}
          summary={
            failure?.slug === pack.slug ? (
              <span className="text-destructive">{failure.message}</span>
            ) : (
              pack.summary
            )
          }
          middle={gameLine(pack.game)}
          action={
            pack.instance ? (
              <InLibrary />
            ) : creating === pack.slug ? (
              <Installing />
            ) : (
              <Button
                variant="outline"
                size="sm"
                aria-label={`Install ${pack.name}`}
                disabled={creating !== null}
                onClick={() => onInstall(pack.slug)}
              >
                Install
              </Button>
            )
          }
        />
      ))}
    </>
  );
}

function PackDetail({
  hit,
  add,
  onBack,
}: {
  hit: PackHit;
  add: AddInstance;
  onBack: () => void;
}) {
  const key = projectKey(hit);
  return (
    <ContentDetail
      key={key}
      asked={detailsOfPacks}
      project={hit}
      blocked={add.installing !== null}
      installing={add.installing === key}
      failure={
        add.installFailure?.key === key ? add.installFailure.message : null
      }
      refreshKey={null}
      wording={PACK_WORDING}
      versionLine={packVersionLine}
      fits={packFits}
      leadStat={(newest) => ({
        label: "Newest",
        value: `${fileVersion(newest, hit.name, null)} · ${packVersionLine(newest)}`,
      })}
      onBack={onBack}
      onInstall={(file: ContentFile) => add.installFile(hit, file)}
      onDismissFailure={add.dismissFailure}
    />
  );
}

function ModpacksTab({
  add,
  featured,
  featuredFailed,
  membership,
  noCurseforge,
  creating,
  failed,
  onInstallPack,
  onOpen,
}: {
  add: AddInstance;
  featured: FeaturedEntry[] | null;
  featuredFailed: boolean;
  membership: Membership;
  noCurseforge: boolean;
  creating: string | null;
  failed: FeaturedFailure | null;
  onInstallPack: (slug: string) => void;
  onOpen: (hit: PackHit) => void;
}) {
  const searchInput = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const resultsKey = add.resultsKey;

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [resultsKey]);

  const searching = add.packSite !== "createrington";
  const pagination = add.results?.pagination ?? null;
  const isFirst = add.page === 0;
  const isLast =
    !searching || pagination === null || add.page >= pagination.totalPages - 1;
  const label = siteLabel(add.packSite);

  return (
    <>
      <div className="flex shrink-0 items-center gap-3 px-5 pt-3">
        <Tabs
          value={add.packSite}
          className="contents"
          onValueChange={(next) => {
            if (noCurseforge && next === "curseforge") return;
            add.setPackSite(next as PackSite);
          }}
        >
          <TabsList aria-label="Site" className="h-8 p-0.5">
            {SITES.map((site) => {
              const unavailable = noCurseforge && site.id === "curseforge";
              return (
                <Hint
                  key={site.id}
                  text={CURSEFORGE_NEEDS_KEY}
                  side="bottom"
                  when={() => unavailable}
                >
                  <SegmentTab
                    value={site.id}
                    aria-disabled={unavailable || undefined}
                    className={cn(unavailable && UNAVAILABLE_TAB)}
                  >
                    <PackSiteDot site={site.id} />
                    {site.label}
                  </SegmentTab>
                </Hint>
              );
            })}
          </TabsList>
        </Tabs>
        <div className="flex-1" />
        <div
          className={cn("flex items-center gap-3", !searching && "invisible")}
        >
          <SortMenu add={add} />
          <FiltersButton add={add} />
        </div>
      </div>
      <div className="relative shrink-0 px-5 py-3">
        <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-7.5 size-4 -translate-y-1/2" />
        <Input
          ref={searchInput}
          autoFocus
          value={add.text}
          placeholder={`Search modpacks on ${label}`}
          aria-label={`Search modpacks on ${label}`}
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
            className="text-muted-foreground hover:text-foreground absolute top-1/2 right-6 -translate-y-1/2 hover:bg-transparent dark:hover:bg-transparent"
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
        ref={list}
        className="border-border min-h-0 flex-1 overflow-y-auto border-t"
      >
        {!searching ? (
          <FeaturedRows
            featured={featured}
            failed={featuredFailed}
            membership={membership}
            search={add.text}
            creating={creating}
            failure={failed}
            onInstall={onInstallPack}
          />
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
            {add.results.projects.map((hit) => {
              const key = projectKey(hit);
              const failure =
                add.installFailure?.key === key ? add.installFailure : null;
              return (
                <PackRow
                  key={key}
                  iconUrl={hit.iconUrl}
                  name={hit.name}
                  author={hit.author}
                  summary={
                    failure ? (
                      <span className="text-destructive">
                        {failure.message}
                      </span>
                    ) : (
                      hit.summary
                    )
                  }
                  middle={
                    <>
                      <Download className="size-3.5 shrink-0" />
                      {formatCount(hit.downloads)}
                    </>
                  }
                  action={
                    add.installing === key ? (
                      <Installing />
                    ) : hit.instance ? (
                      <InLibrary />
                    ) : (
                      <Button
                        variant="outline"
                        size="sm"
                        aria-label={`Install ${hit.name}`}
                        disabled={add.installing !== null || add.loading}
                        onClick={() => add.install(hit)}
                      >
                        Install
                      </Button>
                    )
                  }
                  onOpen={() => onOpen(hit)}
                />
              );
            })}
          </div>
        )}
      </div>
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs">
          {searching ? NOTE : ""}
        </p>
        <Button
          variant="ghost"
          size="sm"
          disabled={isFirst || !searching || add.loading}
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

function ImportTab({
  file,
  noCurseforge,
  onClose,
  onOpenSettings,
}: {
  file: PackFile;
  noCurseforge: boolean;
  onClose: () => void;
  onOpenSettings: () => void;
}) {
  const preview = file.preview;
  const unavailable = noCurseforge && preview?.site === "curseforge";
  return (
    <>
      {file.path && preview ? (
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
          <div className="border-border bg-muted/40 flex items-center gap-3 rounded-lg border p-3 text-sm">
            <PackageTile className="size-9" />
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="truncate leading-[18px] font-medium">
                {preview.name}
              </span>
              <span className="text-muted-foreground truncate text-xs leading-4">
                {SITE_LABELS[preview.site]} · {preview.version} ·{" "}
                {packGameLine(preview.game)} · {preview.files}{" "}
                {preview.files === 1 ? "file" : "files"}
              </span>
            </div>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Choose another file"
              className="text-muted-foreground"
              disabled={file.adding}
              onClick={file.clear}
            >
              <X />
            </Button>
          </div>
          <p className="text-muted-foreground truncate text-[13px]">
            {file.path}
          </p>
        </div>
      ) : (
        <div
          className={cn(
            "text-muted-foreground mx-5 my-4 flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed text-center",
            file.dragging ? "border-primary bg-primary/5" : "border-border",
          )}
        >
          {file.reading ? (
            <LoaderCircle className="size-9 animate-spin" />
          ) : (
            <FileUp className="size-9" />
          )}
          <span className="text-foreground font-medium">
            Drop a modpack file here
          </span>
          <span className="text-[13px]">
            A CurseForge .zip export or a Modrinth .mrpack file
          </span>
          <Button
            variant="outline"
            size="sm"
            className="mt-2"
            disabled={file.reading}
            onClick={file.choose}
          >
            Choose file
          </Button>
        </div>
      )}
      {file.failure ? (
        <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
          <Notice title={file.failure}>
            <Button variant="outline" size="sm" onClick={file.dismissFailure}>
              Dismiss
            </Button>
          </Notice>
        </div>
      ) : (
        unavailable && (
          <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
            <Notice title={CURSEFORGE_UNAVAILABLE} text={CURSEFORGE_NEEDS_KEY}>
              <Button variant="outline" size="sm" onClick={onOpenSettings}>
                Open Settings
              </Button>
            </Notice>
          </div>
        )
      )}
      <Footer>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button
          size="sm"
          className="w-17"
          disabled={!preview || file.adding || unavailable}
          onClick={file.add}
        >
          {file.adding ? <LoaderCircle className="animate-spin" /> : "Add"}
        </Button>
      </Footer>
    </>
  );
}

function loaderVersionPlaceholder(custom: CustomInstance): string {
  if (custom.loader === null) return "None";
  if (custom.loaderVersions === null && !custom.loaderVersionsFailed) {
    return "Loading";
  }
  return "Not available";
}

function CustomTab({
  custom,
  onClose,
}: {
  custom: CustomInstance;
  onClose: () => void;
}) {
  const versions = (custom.minecraftVersions ?? []).map((id) => ({
    id,
    label: id,
  }));
  const loaderVersions = (custom.loaderVersions ?? []).map((loader) => ({
    id: loader.version,
    label: loader.version,
  }));
  const versionsFailed =
    custom.minecraftVersionsFailed || custom.loaderVersionsFailed;
  const notice = custom.failure ?? (versionsFailed ? VERSIONS_FAILED : null);
  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-5 py-4">
        <Field label="Name">
          <Input
            autoFocus
            value={custom.name}
            placeholder={custom.gameName}
            aria-label="Name"
            className="h-8"
            onChange={(event) => custom.setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") custom.create();
            }}
          />
        </Field>
        <div className="grid grid-cols-3 gap-x-6 gap-y-4">
          <Choice
            label="Minecraft version"
            value={custom.minecraftVersion ?? ""}
            options={versions}
            placeholder={
              custom.minecraftVersionsFailed ? "Not available" : "Loading"
            }
            disabled={custom.minecraftVersions === null}
            onChange={custom.setMinecraftVersion}
          />
          <Choice
            label="Loader"
            value={custom.loader ?? NO_LOADER}
            options={LOADERS}
            onChange={(next) =>
              custom.setLoader(next === NO_LOADER ? null : (next as LoaderKind))
            }
          />
          <Choice
            label="Loader version"
            value={custom.loaderVersion ?? ""}
            options={loaderVersions}
            placeholder={loaderVersionPlaceholder(custom)}
            disabled={custom.loader === null || loaderVersions.length === 0}
            onChange={custom.setLoaderVersion}
          />
        </div>
      </div>
      {notice && (
        <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
          <Notice title={notice}>
            <Button
              variant="outline"
              size="sm"
              onClick={
                custom.failure ? custom.dismissFailure : custom.retryVersions
              }
            >
              {custom.failure ? "Dismiss" : "Retry"}
            </Button>
          </Notice>
        </div>
      )}
      <Footer>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button
          size="sm"
          className="w-17"
          disabled={!custom.ready}
          onClick={custom.create}
        >
          {custom.creating ? (
            <LoaderCircle className="animate-spin" />
          ) : (
            "Create"
          )}
        </Button>
      </Footer>
    </>
  );
}

function AddInstanceBody({
  featured,
  featuredFailed,
  membership,
  curseforge,
  onInstallPack,
  onCreated,
  onClose,
  onOpenSettings,
}: Omit<AddInstanceDialogProps, "open">) {
  const [tab, setTab] = useState<AddTab>("modpacks");
  const [detailOf, setDetailOf] = useState<PackHit | null>(null);
  const [creating, setCreating] = useState<string | null>(null);
  const [failed, setFailed] = useState<FeaturedFailure | null>(null);
  const noCurseforge = curseforge === "none";
  const add = useAddInstance(
    onCreated,
    noCurseforge ? "modrinth" : "curseforge",
  );
  const file = usePackFile(tab === "import", onCreated);
  const custom = useCustomInstance(tab === "custom", onCreated);
  const packSite = add.packSite;
  const setPackSite = add.setPackSite;

  useEffect(() => {
    if (noCurseforge && packSite === "curseforge") setPackSite("modrinth");
  }, [noCurseforge, packSite, setPackSite]);

  function installPack(slug: string) {
    setCreating(slug);
    setFailed(null);
    onInstallPack(slug)
      .catch((error: unknown) =>
        setFailed({
          slug,
          message: isFailure(error) ? error.message : INSTALL_FAILED,
        }),
      )
      .finally(() => setCreating(null));
  }

  if (detailOf) {
    return (
      <PackDetail hit={detailOf} add={add} onBack={() => setDetailOf(null)} />
    );
  }

  return (
    <>
      <Header>
        <DialogTitle className="text-base font-semibold">
          Add instance
        </DialogTitle>
        <DialogDescription className="sr-only">
          Browse modpacks, import a modpack file, or set up an instance of your
          own
        </DialogDescription>
        <Tabs
          value={tab}
          className="contents"
          onValueChange={(next) => setTab(next as AddTab)}
        >
          <UnderlineTabsList className="ml-7">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {label}
              </UnderlineTab>
            ))}
          </UnderlineTabsList>
        </Tabs>
      </Header>
      {tab === "modpacks" ? (
        <ModpacksTab
          add={add}
          featured={featured}
          featuredFailed={featuredFailed}
          membership={membership}
          noCurseforge={noCurseforge}
          creating={creating}
          failed={failed}
          onInstallPack={installPack}
          onOpen={setDetailOf}
        />
      ) : tab === "import" ? (
        <ImportTab
          file={file}
          noCurseforge={noCurseforge}
          onClose={onClose}
          onOpenSettings={onOpenSettings}
        />
      ) : (
        <CustomTab custom={custom} onClose={onClose} />
      )}
    </>
  );
}

export function AddInstanceDialog({
  open,
  featured,
  featuredFailed,
  membership,
  curseforge,
  onInstallPack,
  onCreated,
  onClose,
  onOpenSettings,
}: AddInstanceDialogProps) {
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
          <AddInstanceBody
            featured={featured}
            featuredFailed={featuredFailed}
            membership={membership}
            curseforge={curseforge}
            onOpenSettings={onOpenSettings}
            onInstallPack={onInstallPack}
            onCreated={onCreated}
            onClose={onClose}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
