import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "@lingui/core/macro";
import { useLoaded } from "@/hooks/use-loaded";
import type { MainAction } from "@/hooks/use-main-action";
import { isTurnedAway, type Profile } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { ActiveDownload } from "@/lib/downloads";
import { onRunningGame } from "@/lib/game";
import { getPackState, type PackAction, type PackState } from "@/lib/install";
import { listInstances, type Instance } from "@/lib/instances";
import {
  byName,
  getLastPlayed,
  newestPlays,
  withPlayStart,
  statusTone,
  type StatusTone,
} from "@/lib/library";
import { gameLine } from "@/lib/loaders";
import {
  actionOf,
  canAskSite,
  buttonLabel,
  refusalOf,
  percent,
  summary,
  type Activity,
  type Refusal,
} from "@/lib/main-action";
import { modpackOf, type Modpack } from "@/lib/modpack";
import {
  featuredOf,
  listPacks,
  type FeaturedPack,
  type PackOffer,
} from "@/lib/packs";

export interface LibraryEntry {
  id: string;
  name: string;
  modpack: Modpack;
  about: string | null;
  game: string | null;
  lastPlayed: number | null;
  summary: string;
  tone: StatusTone;
  progress: number | null;
  action: PackAction;
  refusal: Refusal;
  behind: boolean;
  label: string;
  busy: boolean;
  playing: boolean;
  known: boolean;
}

export interface Library {
  entries: LibraryEntry[] | null;
  featured: FeaturedPack[] | null;
  featuredFailed: boolean;
  failed: boolean;
  error: unknown;
  playing: string | null;
  retry: () => void;
  refresh: () => void;
}

const IDLE: Activity = { status: "idle" };

function workingKey(downloads: ActiveDownload[]): string {
  const working = downloads
    .filter((download) => !download.queued)
    .map((download) => download.instance);
  return [...new Set(working)].sort().join(" ");
}

export function useLibrary(
  open: Instance,
  action: MainAction,
  downloads: ActiveDownload[],
  profile: Profile,
  curseforge: CurseforgeAccess | null,
  shown: boolean,
): Library {
  const membership = profile.membership;
  const player = profile.uuid;
  const offered = !isTurnedAway(membership);
  const [offers, setOffers] = useState<PackOffer[] | null>(null);
  const [offersFailed, setOffersFailed] = useState(false);
  const [states, setStates] = useState<Record<string, PackState>>({});
  const [played, setPlayed] = useState<Record<string, number>>({});
  const [playsRead, setPlaysRead] = useState(false);
  const [running, setRunning] = useState<string | null>(null);
  const [asked, setAsked] = useState(0);
  const working = workingKey(downloads);
  const [workingBefore, setWorkingBefore] = useState(working);

  if (working !== workingBefore) {
    const now = working.split(" ");
    const ended = workingBefore
      .split(" ")
      .some((id) => id !== "" && !now.includes(id));
    setWorkingBefore(working);
    if (ended) setAsked((count) => count + 1);
  }

  const refresh = useCallback(() => setAsked((count) => count + 1), []);
  const openId = open.id;

  const statesAsked = useRef(0);
  const list = useLoaded(listInstances, {
    active: shown || asked > 0,
    reloadOn: [openId, shown, asked, profile, curseforge],
    onLoaded(listed) {
      const round = ++statesAsked.current;
      const busy = working.split(" ");
      listed
        .filter(
          (instance) => instance.id !== openId && !busy.includes(instance.id),
        )
        .forEach((instance) => {
          getPackState(
            instance.id,
            canAskSite(instance.origin, profile, curseforge),
          )
            .then((state) => {
              if (statesAsked.current === round) {
                setStates((now) => ({ ...now, [instance.id]: state }));
              }
            })
            .catch(() => undefined);
        });
    },
  });
  const instances = list.value;
  const unlisted =
    instances !== null &&
    working
      .split(" ")
      .some(
        (id) =>
          id !== "" &&
          id !== openId &&
          !instances.some((instance) => instance.id === id),
      );
  const [unlistedBefore, setUnlistedBefore] = useState(unlisted);

  if (unlisted !== unlistedBefore) {
    setUnlistedBefore(unlisted);
    if (unlisted) setAsked((count) => count + 1);
  }

  useEffect(() => {
    if (!shown || !offered) return;
    let stale = false;
    listPacks()
      .then((listed) => {
        if (stale) return;
        setOffers(listed);
        setOffersFailed(false);
      })
      .catch(() => {
        if (!stale) setOffersFailed(true);
      });
    return () => {
      stale = true;
    };
  }, [shown, asked, offered, player]);

  useEffect(() => onRunningGame(setRunning), []);

  const playing = action.playing ? openId : running === openId ? null : running;
  const [playingBefore, setPlayingBefore] = useState(playing);

  if (playing !== playingBefore) {
    setPlayingBefore(playing);
    if (playing !== null) {
      setPlayed((now) => withPlayStart(now, playing, Date.now()));
    }
  }

  useEffect(() => {
    if (!shown && asked === 0) return;
    let stale = false;
    getLastPlayed()
      .then((listed) => {
        if (!stale) setPlayed((now) => newestPlays(now, listed));
      })
      .catch(() => undefined)
      .finally(() => {
        if (!stale) setPlaysRead(true);
      });
    return () => {
      stale = true;
    };
  }, [shown, asked, playing]);

  const listed =
    instances === null || !playsRead
      ? null
      : instances.some((instance) => instance.id === open.id)
        ? instances
        : [open, ...instances];

  function buildEntries(): LibraryEntry[] | null {
    if (listed === null) return null;
    return byName(
      listed.map((instance): LibraryEntry => {
        if (instance.id === open.id) {
          return {
            id: open.id,
            name: open.name,
            modpack: modpackOf(open),
            about: open.project?.summary ?? null,
            game: gameLine(action.game),
            lastPlayed: played[open.id] ?? null,
            summary: action.summary,
            tone: statusTone(action.action, action.busy, action.behind),
            progress:
              action.working && action.progress
                ? percent(action.progress)
                : null,
            action: action.action,
            refusal: action.refusal,
            behind: action.behind,
            label: action.label,
            busy: action.busy,
            playing: action.playing,
            known: action.settled && action.checked,
          };
        }
        const pack = states[instance.id] ?? null;
        const run = downloads.find(
          (download) => download.instance === instance.id && !download.queued,
        );
        const plays = playing === instance.id;
        const busy = run !== undefined || plays;
        const label = run ? t`Installing` : plays ? t`Stop` : null;
        const refusal = refusalOf(
          instance.origin.source === "createrington",
          membership,
          actionOf(pack),
        );
        return {
          id: instance.id,
          name: instance.name,
          modpack: modpackOf(instance),
          about: instance.project?.summary ?? null,
          game: gameLine(pack?.game ?? null),
          lastPlayed: played[instance.id] ?? null,
          summary: run
            ? t`Installing`
            : plays
              ? t`Running`
              : summary(IDLE, pack),
          tone: statusTone(actionOf(pack), busy, pack?.behind ?? false),
          progress: run ? percent(run.progress) : null,
          action: actionOf(pack),
          refusal,
          behind: pack?.behind ?? false,
          label: label ?? buttonLabel(IDLE, pack, refusal),
          busy,
          playing: plays,
          known: pack !== null,
        };
      }),
    );
  }

  const entries = buildEntries();

  function featuredPacks(): FeaturedPack[] | null {
    if (listed === null) return null;
    if (!offered) return [];
    if (offers === null) return null;
    return featuredOf(offers, listed);
  }

  return {
    entries,
    featured: featuredPacks(),
    featuredFailed: offered && offersFailed && offers === null,
    failed: list.failed && instances === null,
    error: list.error,
    playing,
    retry: list.retry,
    refresh,
  };
}
