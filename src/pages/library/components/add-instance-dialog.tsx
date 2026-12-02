import { useState } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Dialog, DialogDescription, DialogTitle } from "@createrington/ui";
import type { Membership } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import { firstSite, type ContentPreferences } from "@/lib/settings";
import { fileVersion, projectKey, type ContentFile } from "@/lib/contents";
import { failureText } from "@/lib/failure";
import type { ImportStarted } from "@/lib/importing";
import type { Instance } from "@/lib/instances";
import { detailsOfPacks, packVersionLine, type PackHit } from "@/lib/modpacks";
import type { FeaturedPack } from "@/lib/packs";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { DialogContent, DialogTop } from "@/components/ui/dialog";
import { Tabs, UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import {
  ContentDetail,
  type DetailWording,
} from "@/components/content-detail/content-detail";
import { CustomTab } from "@/pages/library/components/custom-tab";
import { ImportPickStep } from "@/pages/library/components/import-pick-step";
import { ImportTab } from "@/pages/library/components/import-tab";
import type { FeaturedFailure } from "@/pages/library/components/featured-rows";
import { ModpacksTab } from "@/pages/library/components/modpacks-tab";
import {
  useAddInstance,
  type AddInstance,
} from "@/pages/library/hooks/use-add-instance";
import { useCustomInstance } from "@/pages/library/hooks/use-custom-instance";
import { useImport } from "@/pages/library/hooks/use-import";
import { usePackFile } from "@/pages/library/hooks/use-pack-file";

interface AddInstanceDialogProps {
  open: boolean;
  featured: FeaturedPack[] | null;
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

const TABS: { id: AddTab; label: MessageDescriptor }[] = [
  { id: "modpacks", label: msg`Modpacks` },
  {
    id: "import",
    label: msg({
      message: "Import",
      context: "tab",
      comment: "Tab of the Add instance dialog: import from elsewhere",
    }),
  },
  {
    id: "custom",
    label: msg({
      message: "Custom",
      context: "Add instance tab",
      comment: "Tab of the Add instance dialog: set up your own instance",
    }),
  },
];

const INSTALL_FAILED = msg`Could not install the modpack.`;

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
  const wording: DetailWording = {
    installed: () => t`In library`,
    update: t({ message: "Install", comment: "Button: installs the modpack" }),
    nothing: t`No versions`,
    unfit: t({
      message: "Unsupported",
      comment: "A modpack version the launcher cannot install",
    }),
  };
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
      wording={wording}
      versionLine={packVersionLine}
      leadStat={(newest) => ({
        label: t({
          message: "Latest",
          comment: "Label of the newest version of a modpack",
        }),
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
          message: failureText(error, i18n._(INSTALL_FAILED)),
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
      <DialogTop>
        <DialogTitle className="text-base font-semibold">
          {t`Add instance`}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {t`Browse modpacks, import an instance of another launcher or a modpack file, or set up an instance of your own`}
        </DialogDescription>
        <Tabs value={tab} className="contents" onValueChange={setTab}>
          <UnderlineTabsList className="ml-7">
            {TABS.map(({ id, label }) => (
              <UnderlineTab key={id} value={id}>
                {i18n._(label)}
              </UnderlineTab>
            ))}
          </UnderlineTabsList>
        </Tabs>
      </DialogTop>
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
