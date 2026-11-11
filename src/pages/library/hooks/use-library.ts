import { useCallback, useEffect, useState } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import { isTurnedAway, type Profile } from "@/lib/auth";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { ActiveDownload } from "@/lib/downloads";
import { getPackState, type PackAction, type PackState } from "@/lib/install";
import { listInstances, type Instance } from "@/lib/instances";
import {
  byName,
  gameLine,
  getLastPlayed,
  getRunningGame,
  newestPlays,
  withPlayStart,
  statusTone,
  type StatusTone,
} from "@/lib/library";
import {
  actionOf,
  canAskSite,
  buttonLabel,
  refusalOf,
  percent,
  summary,
  type Activity,
  type Refusal,
} from "@/lib/mainAction";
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

export interface FeaturedEntry extends FeaturedPack {
  entry: LibraryEntry | null;
}

export interface Library {
  entries: LibraryEntry[] | null;
  featured: FeaturedEntry[] | null;
  featuredFailed: boolean;
  playing: string | null;
  refresh: () => void;
}

const IDLE: Activity = { status: "idle" };
const GAME_INTERVAL_MS = 2000;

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
  const [instances, setInstances] = useState<Instance[] | null>(null);
  const [offers, setOffers] = useState<PackOffer[] | null>(null);
  const [offersFailed, setOffersFailed] = useState(false);
  const [states, setStates] = useState<Record<string, PackState>>({});
  const [played, setPlayed] = useState<Record<string, number>>({});
  const [playsRead, setPlaysRead] = useState(false);
  const [polled, setPolled] = useState<string | null>(null);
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

  useEffect(() => {
    if (!shown && asked === 0) return;
    let stale = false;
    listInstances()
      .then((listed) => {
        if (stale) return;
        setInstances(listed);
        listed
          .filter((instance) => instance.id !== openId)
          .forEach((instance) => {
            getPackState(
              instance.id,
              canAskSite(instance.origin, profile, curseforge),
            )
              .then((state) => {
                if (!stale) {
                  setStates((now) => ({ ...now, [instance.id]: state }));
                }
              })
              .catch(() => undefined);
          });
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [openId, shown, asked, profile, curseforge]);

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

  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const poll = () => {
      getRunningGame()
        .then((running) => {
          if (!stopped) setPolled(running);
        })
        .catch(() => undefined)
        .finally(() => {
          if (!stopped) timer = setTimeout(poll, GAME_INTERVAL_MS);
        });
    };
    poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);

  const playing = action.playing ? openId : polled === openId ? null : polled;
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
        const label = run ? "Installing" : plays ? "Stop" : null;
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
          summary: run ? "Installing" : plays ? "Running" : summary(IDLE, pack),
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

  function featuredEntries(): FeaturedEntry[] | null {
    if (listed === null) return null;
    if (!offered) return [];
    if (offers === null) return null;
    return featuredOf(offers, listed).map((pack) => ({
      ...pack,
      entry: entries?.find((entry) => entry.id === pack.instance?.id) ?? null,
    }));
  }

  return {
    entries,
    featured: featuredEntries(),
    featuredFailed: offered && offersFailed && offers === null,
    playing,
    refresh,
  };
}
