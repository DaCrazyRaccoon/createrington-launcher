import { useEffect, useMemo, useRef, useState } from "react";
import {
  Dialog,
  DialogDescription,
  DialogTitle,
  Tabs,
} from "@createrington/ui";
import { DialogContent, DialogTop as Header } from "@/components/ui/dialog";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import {
  useAddContent,
  type AddContent,
} from "@/pages/modpack/contents/hooks/use-add-content";
import {
  detailsOfInstance,
  projectKey,
  SITE_LABELS,
  type ContentHit,
  type ContentKind,
  type ContentSite,
} from "@/lib/contents";
import type { CurseforgeAccess } from "@/lib/curseforge";
import {
  firstSite,
  offeredSites,
  type ContentPreferences,
  type ReleaseLevel,
} from "@/lib/settings";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { ConfirmationStep } from "@/pages/modpack/contents/components/ConfirmationStep";
import { ContentDetail } from "@/components/content-detail/content-detail";
import { ImportContentTab } from "@/pages/modpack/contents/components/ImportContentTab";
import { ManualDownloadDialog } from "@/pages/modpack/contents/components/ManualDownloadDialog";
import { SearchContentTab } from "@/pages/modpack/contents/components/SearchContentTab";
import {
  useContentImport,
  type ContentImport,
} from "@/pages/modpack/contents/hooks/use-content-import";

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
  content: ContentPreferences;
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

function AddContentBody({
  instance,
  kind,
  dropped,
  dragging,
  blocked,
  curseforge,
  content,
  contents,
  track,
  onInstallStart,
  onLostFailure,
  onReload,
  onClose,
  onOpenSettings,
}: Omit<AddContentDialogProps, "open">) {
  const noCurseforge = curseforge === "none";
  const blockedSite = noCurseforge ? "curseforge" : null;
  const importing = useContentImport({
    instance,
    track,
    onReload,
    onAdded: onClose,
  });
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
    firstSite(content, blockedSite),
    blockedSite,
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
        sites={offeredSites(content, blockedSite)}
        releases={content.releases}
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
  sites,
  releases,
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
  sites: ContentSite[];
  releases: ReleaseLevel;
  add: AddContent;
  importing: ContentImport;
  importOpen: boolean;
  dragging: boolean;
  onImportOpen: (open: boolean) => void;
  onClose: () => void;
  onOpenSettings: () => void;
}) {
  const [detailOf, setDetailOf] = useState<ContentHit | null>(null);
  const asked = useMemo(() => detailsOfInstance(instance), [instance]);

  const noun = KINDS.find((kind) => kind.id === add.kind)?.noun ?? "";
  const unavailable = noCurseforge && add.site === "curseforge";

  const header = (
    <Header>
      <DialogTitle className="text-base font-semibold">Add content</DialogTitle>
      <DialogDescription className="sr-only">
        {importOpen
          ? "Add mods, resource packs and shaders from files on this computer"
          : `Search ${SITE_LABELS[add.site]} and install content into the instance`}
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
        releases={releases}
        onBack={() => setDetailOf(null)}
        onInstall={(file) => add.installFile(hit, file)}
        onDismissFailure={add.dismissFailure}
      />
    );
  }

  return (
    <>
      {header}
      <SearchContentTab
        add={add}
        sites={sites}
        noun={noun}
        unavailable={unavailable}
        rowBlocked={rowBlocked}
        onOpen={setDetailOf}
        onOpenSettings={onOpenSettings}
      />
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
  content,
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
            content={content}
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
