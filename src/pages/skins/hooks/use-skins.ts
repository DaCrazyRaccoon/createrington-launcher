import { useMemo, useState } from "react";
import { useInstance } from "@/hooks/use-instance";
import { useLoaded } from "@/hooks/use-loaded";
import {
  addSkin,
  chooseSkinFile,
  GAME_RUNNING_HINT,
  getOfferedSkins,
  isSkinFile,
  isWorn,
  listSavedSkins,
  OFFLINE_HINT,
  ownSkinsOf,
  removeSkin,
  skinOfDefault,
  skinOfTrending,
  wearSkin,
  type Skin,
  type SkinVariant,
} from "@/lib/skins";
import { showFailure, showSaved } from "@/components/toasts/show";

interface Arms {
  key: string;
  variant: SkinVariant;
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
  choose: () => void;
  add: (paths: string[]) => void;
  remove: (skin: Skin) => void;
}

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
        ? GAME_RUNNING_HINT
        : profile.offline
          ? OFFLINE_HINT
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
      wearSkin(picked.source, variant ?? picked.variant)
        .then((wearer) => {
          session.worn(wearer);
          setArms(null);
          showSaved(
            "Skin changed",
            "The game shows it the next time you start it.",
          );
          return saved.reload();
        })
        .catch(showFailure)
        .finally(() => setWearing(false));
    },
    choose() {
      chooseSkinFile()
        .then((path) => {
          if (path) added(path);
        })
        .catch(showFailure);
    },
    add(paths) {
      const path = paths.find(isSkinFile);
      if (path) added(path);
      else showFailure({ message: "A skin is a PNG file." });
    },
    remove(skin) {
      if (!skin.saved) return;
      removeSkin(skin.saved)
        .then(() => saved.reload())
        .catch(showFailure);
    },
  };
}
