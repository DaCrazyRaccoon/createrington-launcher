import { useCallback, useEffect, useState } from "react";
import { i18n } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type {
  ContentFile,
  DetailSource,
  ListedVersions,
  ProjectDetails,
  ProjectSource,
} from "@/lib/contents";
import { failureText } from "@/lib/failure";
import {
  useVersionChangelog,
  type Changelog,
} from "@/hooks/use-version-changelog";

export type DetailTab = "overview" | "versions";

export interface ContentDetail {
  details: ProjectDetails | null;
  detailsFailure: string | null;
  tab: DetailTab;
  page: number;
  versions: ListedVersions | null;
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

const DETAILS_FAILURE = msg`Could not load the project.`;
const VERSIONS_FAILURE = msg`Could not load the versions.`;
const NONE_ANSWERED: ReadonlyMap<number, ListedVersions> = new Map();

export function useContentDetail(
  asked: DetailSource,
  source: ProjectSource,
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
  const changelog = useVersionChangelog();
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
    asked
      .details(source, projectId)
      .then((found) => {
        if (!stale) setDetails(found);
      })
      .catch((error: unknown) => {
        if (!stale) {
          setDetailsFailure(failureText(error, i18n._(DETAILS_FAILURE)));
        }
      });
    return () => {
      stale = true;
    };
  }, [asked, source, projectId, round]);

  const versionsKey = `${round}\n${generation}\n${page}`;

  useEffect(() => {
    if (answered.has(page) || versionsFailure?.key === versionsKey) return;
    let stale = false;
    asked
      .versions(source, projectId, page)
      .then((found) => {
        if (stale) return;
        setAnswered((now) => new Map(now).set(page, found));
      })
      .catch((error: unknown) => {
        if (stale) return;
        setVersionsFailure({
          key: versionsKey,
          message: failureText(error, i18n._(VERSIONS_FAILURE)),
        });
      });
    return () => {
      stale = true;
    };
  }, [asked, source, projectId, page, answered, versionsFailure, versionsKey]);

  const goTo = useCallback((next: number) => setPage(Math.max(0, next)), []);

  const retry = useCallback(() => {
    setDetailsFailure(null);
    setVersionsFailure(null);
    setAnswered(NONE_ANSWERED);
    setRound((now) => now + 1);
  }, []);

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
    newest: first?.newest ?? shown?.newest ?? null,
    installed: (shown ?? first)?.installed ?? null,
    changelog: changelog.changelog,
    setTab,
    goTo,
    retry,
    openChangelog: changelog.open,
    closeChangelog: changelog.close,
  };
}
