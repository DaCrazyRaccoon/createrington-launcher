import { useEffect, useRef, useState } from "react";
import type { AuthFailure } from "@/lib/auth";
import { isFailure } from "@/lib/failure";
import type { InstallFailure } from "@/lib/install";
import { loadingRowCount } from "@/lib/paging";
import {
  getPackReleases,
  type PackRelease,
  type PackReleases,
  type Pagination,
} from "@/lib/releases";
import type { MainAction } from "@/hooks/use-main-action";

export interface Releases {
  releases: PackRelease[];
  pagination: Pagination | null;
  page: number;
  loading: boolean;
  loadingRows: number;
  failed: boolean;
  goTo: (page: number) => void;
  retry: () => void;
}

interface KeptPage {
  answer: PackReleases;
  at: number;
  round: number;
}

interface Failure {
  page: number;
  round: number;
  attempt: number;
}

const PAGE_SIZE = 10;
const FRESH_FOR_MS = 5 * 60 * 1000;

export function useReleases(
  instance: string,
  active: boolean,
  action: Pick<MainAction, "installed" | "latest" | "busy" | "playing">,
  onRefused: (error: AuthFailure) => void,
): Releases {
  const [page, setPage] = useState(0);
  const [kept, setKept] = useState<ReadonlyMap<number, KeptPage>>(new Map());
  const [pagination, setPagination] = useState<Pagination | null>(null);
  const [round, setRound] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [listed, setListed] = useState(instance);
  const refused = useRef(onRefused);

  if (instance !== listed) {
    setListed(instance);
    setPage(0);
    setKept(new Map());
    setPagination(null);
    setFailure(null);
  }

  const installedState = `${action.installed}|${action.latest}`;
  const working = action.busy && !action.playing;
  const [seenState, setSeenState] = useState(installedState);
  const [wasWorking, setWasWorking] = useState(working);
  if (working !== wasWorking) {
    setWasWorking(working);
    if (!working) {
      setSeenState(installedState);
      setRound(round + 1);
    }
  } else if (!working && installedState !== seenState) {
    setSeenState(installedState);
    setRound(round + 1);
  }

  useEffect(() => {
    refused.current = onRefused;
  });

  useEffect(() => {
    if (!active) return;
    const held = kept.get(page);
    const fresh =
      held !== undefined &&
      held.round === round &&
      Date.now() - held.at < FRESH_FOR_MS;
    if (fresh) return;

    let stale = false;
    getPackReleases(instance, page, PAGE_SIZE)
      .then((answer) => {
        if (stale) return;
        const lastPage = Math.max(answer.pagination.totalPages - 1, 0);
        if (page > lastPage) {
          setPage(lastPage);
          return;
        }
        setPagination(answer.pagination);
        setKept((pages) =>
          new Map(pages).set(page, { answer, at: Date.now(), round }),
        );
      })
      .catch((error: unknown) => {
        if (stale) return;
        setFailure({ page, round, attempt });
        if (!isFailure<InstallFailure>(error)) return;
        if (error.kind === "not-a-member" || error.kind === "banned") {
          refused.current({ kind: error.kind, message: error.message });
        } else if (error.kind === "signed-out") {
          refused.current({ kind: "session-expired", message: error.message });
        }
      });
    return () => {
      stale = true;
    };
  }, [instance, active, page, round, attempt, kept]);

  const shown = kept.get(page);
  const failed =
    shown === undefined &&
    failure !== null &&
    failure.page === page &&
    failure.round === round &&
    failure.attempt === attempt;

  return {
    releases: shown?.answer.releases ?? [],
    pagination: shown?.answer.pagination ?? pagination,
    page,
    loading: shown === undefined && !failed,
    loadingRows: loadingRowCount(page, PAGE_SIZE, pagination?.total ?? 0),
    failed,
    goTo: setPage,
    retry() {
      setAttempt(attempt + 1);
    },
  };
}
