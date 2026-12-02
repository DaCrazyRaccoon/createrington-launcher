import { useState, type ReactNode } from "react";
import { Button, DropdownMenuItem } from "@createrington/ui";
import { Pencil, Plus, TextCursorInput, Trash2 } from "lucide-react";
import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useFileDrop } from "@/hooks/use-file-drop";
import { menuPointOf, type MenuPoint } from "@/lib/menu-point";
import { blankSheet } from "@/lib/skin-model/paint";
import { loadSheet, pixelsOf } from "@/lib/skin-model/sheets";
import {
  NEW_SKIN_NAME,
  PAINTED_SKIN_NAME,
  paintedNameOf,
  type PlayerSkin,
  type SavedSkin,
  type Skin,
  type SkinVariant,
} from "@/lib/skins";
import { TitledPage } from "@/components/page-frame";
import { showFailure } from "@/components/toasts/show";
import { Caption } from "@/components/ui/caption";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { ContextMenu } from "@/components/ui/context-menu";
import { ErrorState } from "@/components/ui/empty-state";
import { PagePanel } from "@/components/ui/page-panel";
import { AddSkinDialog } from "@/pages/skins/components/add-skin-dialog";
import { SkinEditor } from "@/pages/skins/components/skin-editor";
import { SkinStage, UNNAMED_SKIN } from "@/pages/skins/components/skin-stage";
import { SkinTile } from "@/pages/skins/components/skin-tile";
import { useSkins, type Skins } from "@/pages/skins/hooks/use-skins";

const TILES =
  "grid grid-cols-[repeat(auto-fill,minmax(clamp(84px,7.5cqw,128px),1fr))] gap-3";

const MOST_BASES = 9;
const MY_SKINS = msg`My skins`;
const DEFAULT_SKINS = msg({
  message: "Default",
  comment: "Heading of the group of skins Minecraft comes with",
});
const TRENDING_SKINS = msg({
  message: "Trending",
  comment: "Heading of the group of skins trending this week",
});

interface SkinsPageProps {
  notice: ReactNode;
}

interface Menu {
  skin: Skin;
  at: MenuPoint;
  open: boolean;
}

interface Painting {
  name: string;
  start: Uint8ClampedArray;
  variant: SkinVariant;
  replaces: string | null;
}

interface GroupProps {
  title: string;
  skins: Skin[];
  state: Skins;
  captionOf: (skin: Skin) => string;
  labelOf: (skin: Skin) => string;
  onMenu?: (skin: Skin, at: MenuPoint) => void;
  children?: ReactNode;
}

function Group({
  title,
  skins,
  state,
  captionOf,
  labelOf,
  onMenu,
  children,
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
        {children}
      </div>
    </section>
  );
}

function nameOf(skin: Skin): string {
  return skin.name ?? i18n._(UNNAMED_SKIN);
}

function trendingLabelOf(skin: Skin): string {
  const name = nameOf(skin);
  const note = skin.note ?? "";
  return t`${name}, ${note}`;
}

function removalNoteOf(skin: Skin): string {
  const name = nameOf(skin);
  return t`${name} is removed from the launcher. The skin on your account stays.`;
}

export function SkinsPage({ notice }: SkinsPageProps) {
  const skins = useSkins();
  const [spinning, setSpinning] = useState(true);
  const [menu, setMenu] = useState<Menu | null>(null);
  const [removing, setRemoving] = useState<Skin | null>(null);
  const [naming, setNaming] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [painting, setPainting] = useState<Painting | null>(null);
  const dragging = useFileDrop(painting === null && !adding, skins.add);
  const { picked, own } = skins;

  function keptAs(kept: SavedSkin) {
    setPainting((now) => now && { ...now, replaces: kept.id });
  }

  function paintNew() {
    setPainting({
      name: i18n._(PAINTED_SKIN_NAME),
      start: blankSheet("classic"),
      variant: "classic",
      replaces: null,
    });
  }

  function paintPlayer(player: PlayerSkin): Promise<void> {
    return loadSheet(player.url).then((sheet) =>
      setPainting({
        name: player.name,
        start: pixelsOf(sheet),
        variant: player.variant,
        replaces: null,
      }),
    );
  }

  function paint(skin: Skin, variant: SkinVariant, replaces = skin.saved) {
    loadSheet(skin.picture)
      .then((sheet) =>
        setPainting({
          name: paintedNameOf(skin),
          start: pixelsOf(sheet),
          variant,
          replaces,
        }),
      )
      .catch(showFailure);
  }

  const offered = [...skins.defaults, ...skins.trending];
  const worn = [...(own ?? []), ...offered].find(skins.isWorn);
  const bases = [
    ...(worn ? [worn] : []),
    ...offered.filter((skin) => !skins.isWorn(skin)),
  ].slice(0, MOST_BASES);

  return (
    <>
      <TitledPage
        header={
          <>
            <h1 className="flex-1 text-base font-semibold">{t`Skins`}</h1>
            <Button variant="outline" size="sm" onClick={() => setAdding(true)}>
              <Plus />
              {t`Add`}
            </Button>
          </>
        }
        notice={notice}
      >
        <PagePanel
          label={t`Skins`}
          sunken
          overlay={
            dragging && (
              <div className="border-primary bg-primary/5 text-foreground pointer-events-none absolute inset-2 flex items-center justify-center rounded-lg border border-dashed font-medium">
                {t`Drop to import`}
              </div>
            )
          }
        >
          {skins.failed ? (
            <ErrorState error={skins.error} onRetry={skins.retry}>
              {t`Could not load your skins.`}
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
                  naming={naming === picked.key}
                  onTouch={() => setSpinning(false)}
                  onVariant={skins.setVariant}
                  onWear={skins.wear}
                  onEdit={() => paint(picked, skins.variant)}
                  onRename={
                    picked.saved
                      ? (name) => skins.rename(picked, name)
                      : undefined
                  }
                  onNamed={() => setNaming(null)}
                  onRemove={
                    picked.saved ? () => setRemoving(picked) : undefined
                  }
                />
              )}
              <div className="flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto px-6 pt-4 pb-6">
                <Group
                  title={i18n._(MY_SKINS)}
                  skins={own ?? []}
                  state={skins}
                  captionOf={nameOf}
                  labelOf={nameOf}
                  onMenu={(skin, at) => setMenu({ skin, at, open: true })}
                >
                  {own !== null && (
                    <button
                      type="button"
                      className="group focus-ring flex min-w-0 flex-col gap-1.5 rounded-lg text-left outline-none"
                      onClick={paintNew}
                    >
                      <span className="border-border text-muted-foreground group-hover:text-foreground grid aspect-[3/4] place-items-center rounded-lg border border-dashed transition-colors group-hover:bg-hover">
                        <Plus className="size-5" />
                      </span>
                      <span className="truncate text-[12.5px] leading-tight">
                        {i18n._(NEW_SKIN_NAME)}
                      </span>
                    </button>
                  )}
                </Group>
                {skins.defaults.length > 0 && (
                  <Group
                    title={i18n._(DEFAULT_SKINS)}
                    skins={skins.defaults}
                    state={skins}
                    captionOf={nameOf}
                    labelOf={nameOf}
                  />
                )}
                {skins.trending.length > 0 && (
                  <Group
                    title={i18n._(TRENDING_SKINS)}
                    skins={skins.trending}
                    state={skins}
                    captionOf={(skin) => skin.caption ?? nameOf(skin)}
                    labelOf={trendingLabelOf}
                  />
                )}
              </div>
            </div>
          )}
        </PagePanel>
      </TitledPage>
      <ContextMenu
        at={menu?.open ? menu.at : null}
        label={menu ? nameOf(menu.skin) : t`Skin`}
        onClose={() => setMenu((shown) => shown && { ...shown, open: false })}
      >
        {menu && (
          <>
            <DropdownMenuItem
              onSelect={() => paint(menu.skin, menu.skin.variant)}
            >
              <Pencil />
              {t`Edit`}
            </DropdownMenuItem>
            <DropdownMenuItem
              onSelect={() => {
                skins.pick(menu.skin);
                setNaming(menu.skin.key);
              }}
            >
              <TextCursorInput />
              {t`Rename`}
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onSelect={() => setRemoving(menu.skin)}
            >
              <Trash2 />
              {t`Remove`}
            </DropdownMenuItem>
          </>
        )}
      </ContextMenu>
      <ConfirmDialog
        open={removing !== null}
        title={t`Remove skin?`}
        description={removing && removalNoteOf(removing)}
        confirmLabel={t`Remove`}
        tone="destructive"
        onClose={() => setRemoving(null)}
        onConfirm={() => {
          if (removing) skins.remove(removing);
          setRemoving(null);
        }}
      />
      <AddSkinDialog
        open={adding}
        onDrop={(paths) => {
          if (skins.add(paths)) setAdding(false);
        }}
        onChoose={() => {
          void skins.choose().then((chosen) => {
            if (chosen) setAdding(false);
          });
        }}
        onFound={paintPlayer}
        bases={bases}
        isWorn={skins.isWorn}
        onNew={(base) => {
          if (base) paint(base, base.variant, null);
          else paintNew();
        }}
        onClose={() => setAdding(false)}
      />
      {painting && (
        <SkinEditor
          name={painting.name}
          start={painting.start}
          variant={painting.variant}
          blocked={skins.blocked}
          busy={skins.wearing}
          sources={[
            { title: i18n._(MY_SKINS), skins: own ?? [] },
            { title: i18n._(DEFAULT_SKINS), skins: skins.defaults },
            { title: i18n._(TRENDING_SKINS), skins: skins.trending },
          ].filter((group) => group.skins.length > 0)}
          onKeep={(painted, name) =>
            skins.keepPainted(painted, name, painting.replaces).then((kept) => {
              if (kept) keptAs(kept);
              return kept?.name ?? null;
            })
          }
          onWear={(painted, name) =>
            skins
              .wearPainted(painted, name, painting.replaces)
              .then(({ kept, worn }) => {
                if (kept) keptAs(kept);
                return { kept: kept?.name ?? null, worn };
              })
          }
          onExport={skins.exportPainted}
          onClose={() => setPainting(null)}
        />
      )}
    </>
  );
}
