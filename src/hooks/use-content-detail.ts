import { useCallback, useEffect, useState } from "react";
import {
  getContentChangelog,
  getContentDetails,
  getContentVersions,
  type ContentFile,
  type ContentSite,
  type ContentVersions,
  type ProjectDetails,
} from "../lib/contents";
import { isFailure } from "../lib/failure";

export type DetailTab = "overview" | "versions";

export interface Changelog {
  file: ContentFile;
  text: string | null;
  loading: boolean;
  failure: string | null;
}

export interface ContentDetail {
  details: ProjectDetails | null;
  detailsFailure: string | null;
  tab: DetailTab;
  page: number;
  versions: ContentVersions | null;
  versionsLoading: boolean;
  versionsFailure: string | null;
  newest: ContentFile | null;
  installed: string | null;
  changelog: Changelog | null;
  setTab: (tab: DetailTab) => void;
  goTo: (page: number) => void;
  retry: () => void;
  openChangelog: (file: ContentFile) => void;
  closeChangelog: () => void;
}

interface Failed {
  key: string;
  message: string;
}

const UNKNOWN_FAILURE = "The site could not be asked.";
const ASKED_FOR_CHANGELOGS: ContentSite[] = ["curseforge"];
const NONE_ANSWERED: ReadonlyMap<number, ContentVersions> = new Map();

function messageOf(error: unknown): string {
  return isFailure(error) ? error.message : UNKNOWN_FAILURE;
}

export function useContentDetail(
  instance: string,
  source: ContentSite,
  projectId: string,
  refreshKey: unknown,
): ContentDetail {
  const [details, setDetails] = useState<ProjectDetails | null>(null);
  const [detailsFailure, setDetailsFailure] = useState<string | null>(null);
  const [tab, setTab] = useState<DetailTab>("overview");
  const [page, setPage] = useState(0);
  const [round, setRound] = useState(0);
  const [answered, setAnswered] = useState(NONE_ANSWERED);
  const [versionsFailure, setVersionsFailure] = useState<Failed | null>(null);
  const [changelog, setChangelog] = useState<Changelog | null>(null);
  const [seen, setSeen] = useState(refreshKey);
  const [generation, setGeneration] = useState(0);

  if (refreshKey !== seen) {
    setSeen(refreshKey);
    setGeneration(generation + 1);
    setAnswered(NONE_ANSWERED);
    setVersionsFailure(null);
  }

  useEffect(() => {
    let stale = false;
    getContentDetails(instance, source, projectId)
      .then((found) => {
        if (!stale) setDetails(found);
      })
      .catch((error: unknown) => {
        if (!stale) setDetailsFailure(messageOf(error));
      });
    return () => {
      stale = true;
    };
  }, [instance, source, projectId, round]);

  const versionsKey = `${round}\n${generation}\n${page}`;

  useEffect(() => {
    if (answered.has(page) || versionsFailure?.key === versionsKey) return;
    let stale = false;
    getContentVersions(instance, source, projectId, page)
      .then((found) => {
        if (stale) return;
        setAnswered((now) => new Map(now).set(page, found));
      })
      .catch((error: unknown) => {
        if (stale) return;
        setVersionsFailure({ key: versionsKey, message: messageOf(error) });
      });
    return () => {
      stale = true;
    };
  }, [
    instance,
    source,
    projectId,
    page,
    answered,
    versionsFailure,
    versionsKey,
  ]);

  const goTo = useCallback((next: number) => setPage(Math.max(0, next)), []);

  const retry = useCallback(() => {
    setDetailsFailure(null);
    setVersionsFailure(null);
    setAnswered(NONE_ANSWERED);
    setRound((now) => now + 1);
  }, []);

  const openChangelog = useCallback((file: ContentFile) => {
    if (
      file.changelog !== null ||
      !ASKED_FOR_CHANGELOGS.includes(file.source)
    ) {
      setChangelog({
        file,
        text: file.changelog,
        loading: false,
        failure: null,
      });
      return;
    }
    setChangelog({ file, text: null, loading: true, failure: null });
    getContentChangelog(file.source, file.projectId, file.id)
      .then((text) => {
        setChangelog((now) =>
          now?.file.id === file.id ? { ...now, text, loading: false } : now,
        );
      })
      .catch((error: unknown) => {
        setChangelog((now) =>
          now?.file.id === file.id
            ? { ...now, loading: false, failure: messageOf(error) }
            : now,
        );
      });
  }, []);

  const closeChangelog = useCallback(() => setChangelog(null), []);

  const first = answered.get(0) ?? null;
  const shown = answered.get(page) ?? null;

  return {
    details,
    detailsFailure,
    tab,
    page,
    versions: shown,
    versionsLoading: shown === null && versionsFailure?.key !== versionsKey,
    versionsFailure:
      versionsFailure?.key === versionsKey ? versionsFailure.message : null,
    newest: first?.files[0] ?? null,
    installed: (shown ?? first)?.installed ?? null,
    changelog,
    setTab,
    goTo,
    retry,
    openChangelog,
    closeChangelog,
  };
}
