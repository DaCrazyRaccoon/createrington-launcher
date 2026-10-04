import { useEffect, useRef, useState } from "react";
import type { AuthFailure } from "../lib/auth";
import { isFailure } from "../lib/failure";
import type { InstallFailure } from "../lib/install";
import { loadingRowCount } from "../lib/paging";
import {
  getPackReleases,
  type PackRelease,
  type Pagination,
} from "../lib/releases";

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

interface Request {
  page: number;
}

const PAGE_SIZE = 10;

export function useReleases(
  latest: string | null,
  onRefused: (error: AuthFailure) => void,
): Releases {
  const [request, setRequest] = useState<Request>({ page: 0 });
  const [settled, setSettled] = useState<Request | null>(null);
  const [releases, setReleases] = useState<PackRelease[]>([]);
  const [pagination, setPagination] = useState<Pagination | null>(null);
  const [failed, setFailed] = useState(false);
  const refused = useRef(onRefused);

  useEffect(() => {
    refused.current = onRefused;
  });

  useEffect(() => {
    let stale = false;
    getPackReleases(request.page, PAGE_SIZE)
      .then((answer) => {
        if (stale) return;
        const lastPage = Math.max(answer.pagination.totalPages - 1, 0);
        if (request.page > lastPage) {
          setRequest({ page: lastPage });
          return;
        }
        setReleases(answer.releases);
        setPagination(answer.pagination);
        setFailed(false);
        setSettled(request);
      })
      .catch((error: unknown) => {
        if (stale) return;
        setFailed(true);
        setSettled(request);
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
  }, [request, latest]);

  return {
    releases,
    pagination,
    page: request.page,
    loading: settled !== request,
    loadingRows: loadingRowCount(
      request.page,
      PAGE_SIZE,
      pagination?.total ?? 0,
    ),
    failed: failed && settled === request,
    goTo(page) {
      if (page !== request.page) setRequest({ page });
    },
    retry() {
      setRequest({ page: request.page });
    },
  };
}
