import { useState } from "react";
import {
  Dialog,
  DialogDescription,
  DialogTitle,
  Tabs,
} from "@createrington/ui";
import type { Membership } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import { firstSite, type ContentPreferences } from "@/lib/settings";
import { fileVersion, projectKey, type ContentFile } from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import type { ImportStarted } from "@/lib/importing";
import type { Instance } from "@/lib/instances";
import {
  detailsOfPacks,
  packFits,
  packVersionLine,
  type PackHit,
} from "@/lib/modpacks";
import type { FeaturedPack } from "@/lib/packs";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { DialogContent, DialogTop as Header } from "@/components/ui/dialog";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import {
  ContentDetail,
  type DetailWording,
} from "@/pages/modpack/contents/components/ContentDetail";
import { CustomTab } from "@/pages/library/components/CustomTab";
import { ImportPickStep } from "@/pages/library/components/ImportPickStep";
import { ImportTab } from "@/pages/library/components/ImportTab";
import type { FeaturedFailure } from "@/pages/library/components/FeaturedRows";
import { ModpacksTab } from "@/pages/library/components/ModpacksTab";
import type { FeaturedEntry } from "@/pages/library/hooks/use-library";
import {
  useAddInstance,
  type AddInstance,
} from "@/pages/library/hooks/use-add-instance";
import { useCustomInstance } from "@/pages/library/hooks/use-custom-instance";
import { useImport } from "@/pages/library/hooks/use-import";
import { usePackFile } from "@/pages/library/hooks/use-pack-file";

interface AddInstanceDialogProps {
  open: boolean;
  featured: FeaturedEntry[] | null;
  featuredFailed: boolean;
  membership: Membership;
  curseforge: CurseforgeAccess | null;
  content: ContentPreferences;
  onInstallPack: (pack: FeaturedPack) => Promise<void>;
  onCreated: (instance: Instance) => Promise<void>;
  onImported: (started: ImportStarted) => Promise<void>;
  onClose: () => void;
  onOpenSettings: () => void;
}

type AddTab = "modpacks" | "import" | "custom";

const TABS: { id: AddTab; label: string }[] = [
  { id: "modpacks", label: "Modpacks" },
  { id: "import", label: "Import" },
  { id: "custom", label: "Custom" },
];

const PACK_WORDING: DetailWording = {
  installed: () => "In library",
  update: "Install",
  nothing: "No version of this modpack is listed.",
  unfit: "Not supported",
};

const INSTALL_FAILED = "The modpack could not be installed.";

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

function AddInstanceBody({
  featured,
  featuredFailed,
  membership,
  curseforge,
  content,
  onInstallPack,
  onCreated,
  onImported,
  onClose,
  onOpenSettings,
}: Omit<AddInstanceDialogProps, "open">) {
  const [tab, setTab] = useState<AddTab>("modpacks");
  const [detailOf, setDetailOf] = useState<PackHit | null>(null);
  const [creating, setCreating] = useState<string | null>(null);
  const [failed, setFailed] = useState<FeaturedFailure | null>(null);
  const noCurseforge = curseforge === "none";
  const blockedSite = noCurseforge ? "curseforge" : null;
  const add = useAddInstance(
    onCreated,
    firstSite(content, blockedSite),
    blockedSite,
  );
  const file = usePackFile(tab === "import", onCreated);
  const importing = useImport(tab === "import", onImported);
  const custom = useCustomInstance(tab === "custom", onCreated);

  function installPack(pack: FeaturedPack) {
    setCreating(pack.slug);
    setFailed(null);
    onInstallPack(pack)
      .catch((error: unknown) =>
        setFailed({
          slug: pack.slug,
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

  if (tab === "import" && importing.picked) {
    return (
      <ImportPickStep
        found={importing.picked}
        importing={importing}
        onClose={onClose}
      />
    );
  }

  return (
    <>
      <Header>
        <DialogTitle className="text-base font-semibold">
          Add instance
        </DialogTitle>
        <DialogDescription className="sr-only">
          Browse modpacks, import an instance of another launcher or a modpack
          file, or set up an instance of your own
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
          content={content}
          featured={featured}
          featuredFailed={featuredFailed}
          membership={membership}
          noCurseforge={noCurseforge}
          creating={creating}
          failed={failed}
          onInstallPack={installPack}
          onOpen={setDetailOf}
          onOpenSettings={onOpenSettings}
        />
      ) : tab === "import" ? (
        <ImportTab
          importing={importing}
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
  content,
  onInstallPack,
  onCreated,
  onImported,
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
            content={content}
            featured={featured}
            featuredFailed={featuredFailed}
            membership={membership}
            curseforge={curseforge}
            onOpenSettings={onOpenSettings}
            onInstallPack={onInstallPack}
            onCreated={onCreated}
            onImported={onImported}
            onClose={onClose}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
