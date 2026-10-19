import { useEffect, useState } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import { loadingRowCount } from "@/lib/paging";
import type { Pagination } from "@/lib/releases";
import {
  getInstancePackVersions,
  type PackVersion,
  type PackVersions,
} from "@/lib/modpacks";

export interface PackVersionList {
  files: PackVersion[];
  held: string | null;
  newest: string | null;
  pagination: Pagination | null;
  page: number;
  loading: boolean;
  loadingRows: number;
  failed: boolean;
  goTo: (page: number) => void;
  retry: () => void;
}

interface KeptPage {
  answer: PackVersions;
  round: number;
}

interface Failure {
  page: number;
  round: number;
  attempt: number;
}

const PAGE_SIZE = 20;

export function usePackVersions(
  instance: string,
  active: boolean,
  action: Pick<MainAction, "installed" | "latest" | "busy" | "playing">,
): PackVersionList {
  const [page, setPage] = useState(0);
  const [kept, setKept] = useState<ReadonlyMap<number, KeptPage>>(new Map());
  const [pagination, setPagination] = useState<Pagination | null>(null);
  const [round, setRound] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [listed, setListed] = useState(instance);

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
    if (!active) return;
    const held = kept.get(page);
    if (held !== undefined && held.round === round) return;

    let stale = false;
    getInstancePackVersions(instance, page)
      .then((answer) => {
        if (stale) return;
        const lastPage = Math.max(answer.pagination.totalPages - 1, 0);
        if (page > lastPage) {
          setPage(lastPage);
          return;
        }
        setPagination(answer.pagination);
        setKept((pages) => new Map(pages).set(page, { answer, round }));
      })
      .catch(() => {
        if (!stale) setFailure({ page, round, attempt });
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
  const limit = pagination?.limit ?? PAGE_SIZE;

  return {
    files: shown?.answer.files ?? [],
    held: shown?.answer.held ?? null,
    newest: shown?.answer.newest ?? null,
    pagination: shown?.answer.pagination ?? pagination,
    page,
    loading: shown === undefined && !failed,
    loadingRows: loadingRowCount(page, limit, pagination?.total ?? 0),
    failed,
    goTo: setPage,
    retry() {
      setAttempt(attempt + 1);
    },
  };
}
