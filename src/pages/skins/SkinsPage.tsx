import { useState, type ReactNode } from "react";
import { Button, DropdownMenuItem } from "@createrington/ui";
import { FolderOpen, Trash2 } from "lucide-react";
import { useFileDrop } from "@/hooks/use-file-drop";
import { menuPointOf, type MenuPoint } from "@/lib/menuPoint";
import type { Skin } from "@/lib/skins";
import { TitledPage } from "@/components/page-frame";
import { Caption } from "@/components/ui/caption";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { ContextMenu } from "@/components/ui/context-menu";
import { ErrorState } from "@/components/ui/empty-state";
import { Muted } from "@/components/ui/muted";
import { PagePanel } from "@/components/ui/page-panel";
import { SkinStage, UNNAMED_SKIN } from "@/pages/skins/components/SkinStage";
import { SkinTile } from "@/pages/skins/components/SkinTile";
import { useSkins, type Skins } from "@/pages/skins/hooks/use-skins";

const TILES = "grid grid-cols-[repeat(auto-fill,minmax(84px,1fr))] gap-3";

interface SkinsPageProps {
  notice: ReactNode;
}

interface Menu {
  skin: Skin;
  at: MenuPoint;
  open: boolean;
}

interface GroupProps {
  title: string;
  skins: Skin[];
  state: Skins;
  captionOf: (skin: Skin) => string;
  labelOf: (skin: Skin) => string;
  onMenu?: (skin: Skin, at: MenuPoint) => void;
}

function Group({
  title,
  skins,
  state,
  captionOf,
  labelOf,
  onMenu,
}: GroupProps) {
  return (
    <section aria-label={title} className="flex flex-col gap-2.5">
      <Caption as="h2">{title}</Caption>
      <div className={TILES}>
        {skins.map((skin) => (
          <SkinTile
            key={skin.key}
            skin={skin}
            label={labelOf(skin)}
            caption={captionOf(skin)}
            picked={state.picked?.key === skin.key}
            worn={state.isWorn(skin)}
            onPick={() => state.pick(skin)}
            onMenu={
              onMenu && skin.saved
                ? (event) => {
                    event.preventDefault();
                    onMenu(skin, menuPointOf(event));
                  }
                : undefined
            }
          />
        ))}
      </div>
    </section>
  );
}

function nameOf(skin: Skin): string {
  return skin.name ?? UNNAMED_SKIN;
}

export function SkinsPage({ notice }: SkinsPageProps) {
  const skins = useSkins();
  const [spinning, setSpinning] = useState(true);
  const [menu, setMenu] = useState<Menu | null>(null);
  const [removing, setRemoving] = useState<Skin | null>(null);
  const dragging = useFileDrop(true, skins.add);
  const { picked, own } = skins;

  return (
    <>
      <TitledPage
        header={
          <>
            <h1 className="flex-1 text-base font-semibold">Skins</h1>
            <Button variant="outline" size="sm" onClick={skins.choose}>
              <FolderOpen />
              Open a file
            </Button>
          </>
        }
        notice={notice}
      >
        <PagePanel
          label="Skins"
          sunken
          overlay={
            dragging && (
              <div className="border-primary bg-primary/5 text-foreground pointer-events-none absolute inset-2 flex items-center justify-center rounded-lg border border-dashed font-medium">
                Drop a skin to keep it
              </div>
            )
          }
        >
          {skins.failed ? (
            <ErrorState error={skins.error} onRetry={skins.retry}>
              Your skins could not be read.
            </ErrorState>
          ) : (
            <div className="@container flex min-h-0 flex-1">
              {picked && (
                <SkinStage
                  skin={picked}
                  variant={skins.variant}
                  worn={skins.isWorn(picked)}
                  wearing={skins.wearing}
                  blocked={skins.blocked}
                  spinning={spinning}
                  onTouch={() => setSpinning(false)}
                  onVariant={skins.setVariant}
                  onWear={skins.wear}
                  onRemove={
                    picked.saved ? () => setRemoving(picked) : undefined
                  }
                />
              )}
              <div className="flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto px-6 pt-4 pb-6">
                {own !== null && own.length === 0 ? (
                  <section
                    aria-label="Your skins"
                    className="flex flex-col gap-2.5"
                  >
                    <Caption as="h2">Your skins</Caption>
                    <Muted>A skin you open from a file is kept here.</Muted>
                  </section>
                ) : (
                  <Group
                    title="Your skins"
                    skins={own ?? []}
                    state={skins}
                    captionOf={nameOf}
                    labelOf={nameOf}
                    onMenu={(skin, at) => setMenu({ skin, at, open: true })}
                  />
                )}
                {skins.defaults.length > 0 && (
                  <Group
                    title="Default"
                    skins={skins.defaults}
                    state={skins}
                    captionOf={nameOf}
                    labelOf={nameOf}
                  />
                )}
                {skins.trending.length > 0 && (
                  <Group
                    title="Trending this week"
                    skins={skins.trending}
                    state={skins}
                    captionOf={(skin) => skin.caption ?? nameOf(skin)}
                    labelOf={(skin) => `${nameOf(skin)}, ${skin.note ?? ""}`}
                  />
                )}
              </div>
            </div>
          )}
        </PagePanel>
      </TitledPage>
      <ContextMenu
        at={menu?.open ? menu.at : null}
        label={menu ? nameOf(menu.skin) : "Skin"}
        onClose={() => setMenu((shown) => shown && { ...shown, open: false })}
      >
        {menu && (
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => setRemoving(menu.skin)}
          >
            <Trash2 />
            Remove
          </DropdownMenuItem>
        )}
      </ContextMenu>
      <ConfirmDialog
        open={removing !== null}
        title="Remove this skin?"
        description={
          removing &&
          `${nameOf(removing)} leaves the launcher. The skin on your account stays as it is.`
        }
        confirmLabel="Remove"
        tone="destructive"
        onClose={() => setRemoving(null)}
        onConfirm={() => {
          if (removing) skins.remove(removing);
          setRemoving(null);
        }}
      />
    </>
  );
}
