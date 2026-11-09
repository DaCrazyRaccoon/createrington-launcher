import { Button, Input } from "@createrington/ui";
import { LoaderCircle } from "lucide-react";
import { LOADER_LABELS } from "@/lib/contents";
import { LOADER_KINDS } from "@/lib/custom";
import type { LoaderKind } from "@/lib/install";
import { DialogBottom as Footer, DialogNotice } from "@/components/ui/dialog";
import { Notice } from "@/components/ui/notice";
import {
  Choice,
  Field,
} from "@/pages/modpack/contents/components/SearchFilters";
import type { CustomInstance } from "@/pages/library/hooks/use-custom-instance";

const NO_LOADER = "none";

const LOADERS: { id: string; label: string }[] = [
  { id: NO_LOADER, label: "None" },
  ...LOADER_KINDS.map((kind) => ({ id: kind, label: LOADER_LABELS[kind] })),
];

const VERSIONS_FAILED = "The versions could not be loaded.";

function loaderVersionPlaceholder(custom: CustomInstance): string {
  if (custom.loader === null) return "None";
  if (custom.loaderVersions === null && !custom.loaderVersionsFailed) {
    return "Loading";
  }
  return "Not available";
}

export function CustomTab({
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
        <DialogNotice>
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
        </DialogNotice>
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
