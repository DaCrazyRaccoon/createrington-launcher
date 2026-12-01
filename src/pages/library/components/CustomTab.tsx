import { Button, Input, Spinner } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { LoaderKind } from "@/lib/install";
import { LOADER_KINDS, LOADER_NAMES } from "@/lib/loaders";
import { DialogBottom, DialogNotice } from "@/components/ui/dialog";
import { Notice } from "@/components/ui/notice";
import { Choice, Field } from "@/components/filter-fields";
import type { CustomInstance } from "@/pages/library/hooks/use-custom-instance";

const NO_LOADER = "none";

const NO_LOADER_LABEL = msg({
  message: "None",
  context: "Mod loader",
  comment: "No mod loader",
});

const VERSIONS_FAILED = msg`Could not load the versions.`;

function loaderVersionPlaceholder(custom: CustomInstance): string {
  if (custom.loader === null) {
    return t({
      message: "None",
      context: "Loader version",
      comment: "No loader version to pick",
    });
  }
  if (custom.loaderVersions === null && !custom.loaderVersionsFailed) {
    return t`Loading`;
  }
  return t({
    message: "Unavailable",
    context: "Version list",
    comment: "No versions could be loaded",
  });
}

export function CustomTab({
  custom,
  onClose,
}: {
  custom: CustomInstance;
  onClose: () => void;
}) {
  const loaders = [
    { id: NO_LOADER, label: i18n._(NO_LOADER_LABEL) },
    ...LOADER_KINDS.map((kind) => ({ id: kind, label: LOADER_NAMES[kind] })),
  ];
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
  const notice =
    custom.failure ?? (versionsFailed ? i18n._(VERSIONS_FAILED) : null);
  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-5 py-4">
        <Field label={t`Name`}>
          <Input
            autoFocus
            value={custom.name}
            placeholder={custom.gameName}
            aria-label={t`Name`}
            className="h-8"
            onChange={(event) => custom.setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") custom.create();
            }}
          />
        </Field>
        <div className="grid grid-cols-3 gap-x-6 gap-y-4">
          <Choice
            label={t`Minecraft version`}
            value={custom.minecraftVersion ?? ""}
            options={versions}
            placeholder={
              custom.minecraftVersionsFailed
                ? t({
                    message: "Unavailable",
                    context: "Version list",
                    comment: "No versions could be loaded",
                  })
                : t`Loading`
            }
            disabled={custom.minecraftVersions === null}
            onChange={custom.setMinecraftVersion}
          />
          <Choice
            label={t`Loader`}
            value={custom.loader ?? NO_LOADER}
            options={loaders}
            onChange={(next) =>
              custom.setLoader(next === NO_LOADER ? null : (next as LoaderKind))
            }
          />
          <Choice
            label={t`Loader version`}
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
              {custom.failure ? t`Dismiss` : t`Try again`}
            </Button>
          </Notice>
        </DialogNotice>
      )}
      <DialogBottom>
        <span className="flex-1" />
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Button
          size="sm"
          className="w-17"
          disabled={!custom.ready}
          onClick={custom.create}
        >
          {custom.creating ? <Spinner /> : t`Create`}
        </Button>
      </DialogBottom>
    </>
  );
}
