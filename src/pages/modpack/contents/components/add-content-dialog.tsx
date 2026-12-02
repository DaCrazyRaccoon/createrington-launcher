import { useEffect, useMemo, useRef, useState } from "react";
import { t } from "@lingui/core/macro";
import { Dialog, DialogDescription, DialogTitle } from "@createrington/ui";
import { DialogContent, DialogTop } from "@/components/ui/dialog";
import { Tabs, UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { useInstance } from "@/hooks/use-instance";
import {
  isBusyWith,
  useAddContent,
} from "@/pages/modpack/contents/hooks/use-add-content";
import {
  detailsOfInstance,
  KIND_OF_FOLDER,
  kindsLabel,
  PACK_FOLDERS,
  projectKey,
  SITE_LABELS,
  type ContentHit,
  type ContentKind,
} from "@/lib/contents";
import { firstSite, offeredSites } from "@/lib/settings";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { ConfirmationStep } from "@/pages/modpack/contents/components/confirmation-step";
import { ContentDetail } from "@/components/content-detail/content-detail";
import { ImportContentTab } from "@/pages/modpack/contents/components/import-content-tab";
import { ManualDownloadDialog } from "@/pages/modpack/contents/components/manual-download-dialog";
import { SearchContentTab } from "@/pages/modpack/contents/components/search-content-tab";
import { useContentImport } from "@/pages/modpack/contents/hooks/use-content-import";

export interface DroppedFiles {
  paths: string[];
  turn: number;
}

interface AddContentDialogProps {
  kind: ContentKind;
  open: boolean;
  dropped: DroppedFiles | null;
  dragging: boolean;
  onClose: () => void;
  onOpenSettings: () => void;
}

const KINDS: ContentKind[] = PACK_FOLDERS.map(
  (folder) => KIND_OF_FOLDER[folder],
);

const IMPORT_TAB = "import";

function AddContentBody({
  kind,
  dropped,
  dragging,
  onClose,
  onOpenSettings,
}: Omit<AddContentDialogProps, "open">) {
  const state = useInstance();
  const { curseforge, content, contents, action } = state;
  const { track, reportFailure } = state.contentActions;
  const instance = state.instance.id;
  const blocked = action.contentLocked;
  const noCurseforge = curseforge === "none";
  const blockedSite = noCurseforge ? "curseforge" : null;
  const importing = useContentImport({
    instance,
    track,
    onReload: contents.reload,
    onAdded: onClose,
  });
  const [importOpen, setImportOpen] = useState(dropped !== null);
  const [detailOf, setDetailOf] = useState<ContentHit | null>(null);
  const asked = useMemo(() => detailsOfInstance(instance), [instance]);
  const handled = useRef<number | null>(null);

  useEffect(() => {
    if (!dropped || handled.current === dropped.turn) return;
    handled.current = dropped.turn;
    setImportOpen(true);
    importing.take(dropped.paths);
  }, [dropped, importing]);

  const add = useAddContent({
    instance,
    firstKind: kind,
    firstSite: firstSite(content, blockedSite),
    blockedSite,
    contents,
    track,
    onStart: action.joinContent,
    onLostFailure: reportFailure,
  });
  const { step } = add;
  const rowBlocked = blocked || add.busy;
  const site = SITE_LABELS[add.site];

  const header = (
    <DialogTop>
      <DialogTitle className="text-base font-semibold">
        {t`Add content`}
      </DialogTitle>
      <DialogDescription className="sr-only">
        {importOpen
          ? t`Add mods, resource packs and shaders from files on this computer`
          : t`Search ${site} and install content into the instance`}
      </DialogDescription>
      <Tabs
        value={importOpen ? IMPORT_TAB : add.kind}
        className="contents"
        onValueChange={(next) => {
          setImportOpen(next === IMPORT_TAB);
          if (next !== IMPORT_TAB && next !== add.kind) {
            add.setKind(next);
          }
        }}
      >
        <UnderlineTabsList className="ml-7">
          {KINDS.map((kind) => (
            <UnderlineTab key={kind} value={kind}>
              {kindsLabel(kind)}
            </UnderlineTab>
          ))}
          <UnderlineTab value={IMPORT_TAB}>{t`Import`}</UnderlineTab>
        </UnderlineTabsList>
      </Tabs>
    </DialogTop>
  );

  function screen() {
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
    if (step.kind === "confirming") {
      return (
        <ConfirmationStep
          confirmation={step}
          blocked={blocked}
          onToggle={add.toggle}
          onBack={add.cancelConfirmation}
          onInstall={add.confirmInstall}
        />
      );
    }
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
          installing={isBusyWith(step, key)}
          failure={add.failure}
          refreshKey={add.installedNow}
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
          sites={offeredSites(content, blockedSite)}
          unavailable={noCurseforge && add.site === "curseforge"}
          rowBlocked={rowBlocked}
          onOpen={setDetailOf}
          onOpenSettings={onOpenSettings}
        />
      </>
    );
  }

  return (
    <>
      {screen()}
      <ManualDownloadDialog
        instance={instance}
        plan={step.kind === "manual" ? step.plan : null}
        blocked={rowBlocked}
        onInstallElsewhere={add.installElsewhere}
        onClose={add.closeManual}
      />
    </>
  );
}

export function AddContentDialog({
  kind,
  open,
  dropped,
  dragging,
  onClose,
  onOpenSettings,
}: AddContentDialogProps) {
  const instance = useInstance().instance.id;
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
            kind={kind}
            dropped={dropped}
            dragging={dragging}
            onClose={onClose}
            onOpenSettings={onOpenSettings}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
