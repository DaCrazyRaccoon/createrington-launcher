import { useMemo, useState } from "react";
import { i18n } from "@lingui/core";
import { useInstance } from "@/hooks/use-instance";
import { useLoaded } from "@/hooks/use-loaded";
import {
  addSkin,
  chooseSkinFile,
  chooseSkinTarget,
  exportSkin,
  GAME_RUNNING_HINT,
  getOfferedSkins,
  isSkinFile,
  isWorn,
  keepPaintedSkin,
  listSavedSkins,
  OFFLINE_HINT,
  ownSkinsOf,
  removeSkin,
  renameSkin,
  skinOfDefault,
  skinOfTrending,
  wearSkin,
  type SavedSkin,
  type Skin,
  type SkinSource,
  type SkinVariant,
} from "@/lib/skins";
import { showFailure, showSaved } from "@/components/toasts/show";

interface Arms {
  key: string;
  variant: SkinVariant;
}

export interface Painted {
  image: string;
  variant: SkinVariant;
}

export interface WornPainted {
  kept: SavedSkin | null;
  worn: boolean;
}

export interface Skins {
  own: Skin[] | null;
  defaults: Skin[];
  trending: Skin[];
  failed: boolean;
  error: unknown;
  retry: () => void;
  picked: Skin | null;
  variant: SkinVariant;
  wearing: boolean;
  blocked: string | null;
  isWorn: (skin: Skin) => boolean;
  pick: (skin: Skin) => void;
  setVariant: (variant: SkinVariant) => void;
  wear: () => void;
  choose: () => Promise<boolean>;
  add: (paths: string[]) => boolean;
  remove: (skin: Skin) => void;
  rename: (skin: Skin, name: string) => Promise<void>;
  keepPainted: (
    painted: Painted,
    name: string,
    replaces: string | null,
  ) => Promise<SavedSkin | null>;
  wearPainted: (
    painted: Painted,
    name: string,
    replaces: string | null,
  ) => Promise<WornPainted>;
  exportPainted: (painted: Painted, name: string) => void;
}

const WORN_TITLE = "Skin applied";
const WORN_TEXT = "Shows the next time you start the game.";

export function useSkins(): Skins {
  const { profile, session, library } = useInstance();
  const saved = useLoaded(listSavedSkins);
  const offered = useLoaded(getOfferedSkins);
  const [pickedKey, setPickedKey] = useState<string | null>(null);
  const [arms, setArms] = useState<Arms | null>(null);
  const [wearing, setWearing] = useState(false);

  const own = useMemo(
    () => (saved.value ? ownSkinsOf(saved.value, profile) : null),
    [saved.value, profile],
  );
  const defaults = useMemo(
    () => (offered.value?.defaults ?? []).map(skinOfDefault),
    [offered.value],
  );
  const trending = useMemo(
    () => (offered.value?.trending ?? []).map(skinOfTrending),
    [offered.value],
  );

  const every = [...(own ?? []), ...defaults, ...trending];
  const picked =
    every.find((skin) => skin.key === pickedKey) ??
    every.find((skin) => isWorn(skin, profile)) ??
    every[0] ??
    null;
  const variant =
    arms && picked && arms.key === picked.key ? arms.variant : picked?.variant;

  function added(path: string) {
    addSkin(path)
      .then((kept) => saved.reload().then(() => kept))
      .then((kept) => setPickedKey(`saved:${kept.id}`))
      .catch(showFailure);
  }

  function worn(source: SkinSource, arms: SkinVariant): Promise<void> {
    return wearSkin(source, arms).then((wearer) => {
      session.worn(wearer);
      setArms(null);
      showSaved(WORN_TITLE, WORN_TEXT);
      return saved.reload();
    });
  }

  function kept(
    painted: Painted,
    name: string,
    replaces: string | null,
  ): Promise<SavedSkin> {
    return keepPaintedSkin(name, painted.variant, painted.image, replaces).then(
      (skin) =>
        saved.reload().then(() => {
          setPickedKey(`saved:${skin.id}`);
          setArms(null);
          return skin;
        }),
    );
  }

  return {
    own,
    defaults,
    trending,
    failed: saved.failed,
    error: saved.error,
    retry: saved.retry,
    picked,
    variant: variant ?? "classic",
    wearing,
    blocked:
      library.playing !== null
        ? i18n._(GAME_RUNNING_HINT)
        : profile.offline
          ? i18n._(OFFLINE_HINT)
          : null,
    isWorn: (skin) => isWorn(skin, profile),
    pick(skin) {
      setPickedKey(skin.key);
    },
    setVariant(next) {
      if (picked) setArms({ key: picked.key, variant: next });
    },
    wear() {
      if (!picked?.source || wearing) return;
      setWearing(true);
      worn(picked.source, variant ?? picked.variant)
        .catch(showFailure)
        .finally(() => setWearing(false));
    },
    choose() {
      return chooseSkinFile().then(
        (path) => {
          if (path) added(path);
          return path !== null;
        },
        (error: unknown) => {
          showFailure(error);
          return false;
        },
      );
    },
    add(paths) {
      const path = paths.find(isSkinFile);
      if (path) added(path);
      else showFailure({ message: "A skin must be a PNG file." });
      return path !== undefined;
    },
    remove(skin) {
      if (!skin.saved) return;
      removeSkin(skin.saved)
        .then(() => saved.reload())
        .catch(showFailure);
    },
    rename(skin, name) {
      if (!skin.saved) return Promise.resolve();
      return renameSkin(skin.saved, name)
        .then(() => saved.reload())
        .then(() => undefined, showFailure);
    },
    keepPainted(painted, name, replaces) {
      setWearing(true);
      return kept(painted, name, replaces)
        .then((skin) => {
          showSaved("Skin saved", skin.name);
          return skin;
        })
        .catch((error: unknown) => {
          showFailure(error);
          return null;
        })
        .finally(() => setWearing(false));
    },
    wearPainted(painted, name, replaces) {
      setWearing(true);
      return kept(painted, name, replaces)
        .then((skin) =>
          worn({ from: "saved", id: skin.id }, painted.variant).then(
            () => ({ kept: skin, worn: true }),
            (error: unknown) => {
              showFailure(error);
              return { kept: skin, worn: false };
            },
          ),
        )
        .catch((error: unknown) => {
          showFailure(error);
          return { kept: null, worn: false };
        })
        .finally(() => setWearing(false));
    },
    exportPainted(painted, name) {
      chooseSkinTarget(name)
        .then((path) => {
          if (!path) return;
          return exportSkin(path, painted.image).then(() =>
            showSaved("Skin exported", path),
          );
        })
        .catch(showFailure);
    },
  };
}
