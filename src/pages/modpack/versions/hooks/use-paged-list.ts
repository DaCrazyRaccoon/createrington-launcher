import { useEffect, useState } from "react";
import { useLatest } from "@/hooks/use-latest";
import { retryAtOf } from "@/lib/failure";
import { loadingRowCount } from "@/lib/paging";
import type { Pagination } from "@/lib/releases";

export interface Paging {
  pagination: Pagination | null;
  page: number;
  loading: boolean;
  loadingRows: number;
  failed: boolean;
  error: unknown;
  retryAt: number | null;
  goTo: (page: number) => void;
  retry: () => void;
}

export interface PagedList<Answer> extends Paging {
  answer: Answer | null;
}

export interface PagedListOptions {
  key: string;
  active: boolean;
  round: number;
  pageSize: number;
  freshForMs?: number;
  onFailure?: (error: unknown) => void;
}

interface KeptPage<Answer> {
  answer: Answer;
  at: number;
  round: number;
}

interface Failure {
  page: number;
  round: number;
  attempt: number;
  error: unknown;
  retryAt: number | null;
}

export function usePagedList<Answer extends { pagination: Pagination }>(
  load: (page: number) => Promise<Answer>,
  {
    key,
    active,
    round,
    pageSize,
    freshForMs = Infinity,
    onFailure,
  }: PagedListOptions,
): PagedList<Answer> {
  const [page, setPage] = useState(0);
  const [kept, setKept] = useState<ReadonlyMap<number, KeptPage<Answer>>>(
    new Map(),
  );
  const [pagination, setPagination] = useState<Pagination | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState<Failure | null>(null);
  const loading = useLatest(load);
  const failing = useLatest(onFailure);

  const [seenKey, setSeenKey] = useState(key);
  if (key !== seenKey) {
    setSeenKey(key);
    setPage(0);
    setKept(new Map());
    setPagination(null);
    setFailure(null);
  }

  useEffect(() => {
    if (!active) return;
    const held = kept.get(page);
    const fresh =
      held !== undefined &&
      held.round === round &&
      Date.now() - held.at < freshForMs;
    if (fresh) return;

    let stale = false;
    loading.current(page).then(
      (answer) => {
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
      },
      (error: unknown) => {
        if (stale) return;
        setFailure({
          page,
          round,
          attempt,
          error,
          retryAt: retryAtOf(error),
        });
        failing.current?.(error);
      },
    );
    return () => {
      stale = true;
    };
  }, [key, active, page, round, attempt, kept, freshForMs, loading, failing]);

  const shown = kept.get(page);
  const failed =
    shown === undefined &&
    failure !== null &&
    failure.page === page &&
    failure.round === round &&
    failure.attempt === attempt;
  const limit = pagination?.limit ?? pageSize;

  return {
    answer: shown?.answer ?? null,
    pagination: shown?.answer.pagination ?? pagination,
    page,
    loading: shown === undefined && !failed,
    loadingRows: loadingRowCount(page, limit, pagination?.total ?? 0),
    failed,
    error: failed && failure ? failure.error : null,
    retryAt: failed && failure ? failure.retryAt : null,
    goTo: setPage,
    retry() {
      setAttempt(attempt + 1);
    },
  };
}
