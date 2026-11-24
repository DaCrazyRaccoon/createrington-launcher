import { useCallback, useEffect, useMemo, useState } from "react";
import {
  activeFilters,
  filtersFor,
  getContentCategories,
  getFiltersOffered,
  NO_NARROWING,
  type ContentCategory,
  type ContentKind,
  type ContentSite,
  type ContentSort,
  type ContentTarget,
  type FiltersOffered,
  type Narrowing,
  type SearchSource,
} from "@/lib/contents";
import { failureText } from "@/lib/failure";
import { useLatest } from "@/hooks/use-latest";
import { useLoaded } from "@/hooks/use-loaded";
import { useSearchQuery } from "@/hooks/use-search-query";

export interface SiteSearch<Hits> {
  kind: ContentKind;
  site: ContentSite;
  text: string;
  page: number;
  results: Hits | null;
  resultsKey: string | null;
  loading: boolean;
  failure: string | null;
  sort: ContentSort | null;
  categoryList: ContentCategory[] | null;
  categoriesFailed: boolean;
  offered: FiltersOffered | null;
  narrowing: Narrowing;
  filterCount: number;
  setKind: (kind: ContentKind) => void;
  setSite: (site: ContentSite) => void;
  setSort: (sort: ContentSort) => void;
  narrow: (narrowing: Narrowing) => void;
  countWith: (narrowing: Narrowing) => Promise<number>;
  retryCategories: () => void;
  setText: (text: string) => void;
  submit: () => void;
  goTo: (page: number) => void;
  dismissFailure: () => void;
  refresh: () => void;
}

export interface Narrowable extends Pick<
  SiteSearch<unknown>,
  | "kind"
  | "site"
  | "sort"
  | "categoryList"
  | "categoriesFailed"
  | "offered"
  | "narrowing"
  | "filterCount"
  | "setSort"
  | "narrow"
  | "countWith"
  | "retryCategories"
> {
  target: ContentTarget | null;
  minecraftVersions: string[] | null;
}

export interface SiteSearchOptions {
  firstSite: ContentSite;
  firstKind: ContentKind;
  blockedSite: ContentSite | null;
  paused?: boolean;
}

interface Failed {
  key: string;
  message: string;
}

interface Shown<Hits> {
  key: string;
  hits: Hits;
}

const UNKNOWN_FAILURE = "The site could not be asked.";
const NONE_ANSWERED: ReadonlyMap<string, never> = new Map<string, never>();
const NONE_LISTED: ReadonlyMap<string, ContentCategory[]> = new Map();

export function useSiteSearch<Hits extends { sort: ContentSort }>(
  source: SearchSource<Hits>,
  { firstSite, firstKind, blockedSite, paused = false }: SiteSearchOptions,
): SiteSearch<Hits> {
  const [site, setSiteState] = useState<ContentSite>(firstSite);
  const [kind, setKindState] = useState<ContentKind>(firstKind);
  const [text, setText] = useState("");
  const { query, submit: submitQuery } = useSearchQuery(text);
  const [page, setPage] = useState(0);
  const [answered, setAnswered] =
    useState<ReadonlyMap<string, Hits>>(NONE_ANSWERED);
  const [outdated, setOutdated] = useState<string | null>(null);
  const [shown, setShown] = useState<Shown<Hits> | null>(null);
  const [failure, setFailure] = useState<Failed | null>(null);
  const [sort, setSortState] = useState<ContentSort | null>(null);
  const [narrowing, setNarrowing] = useState(NO_NARROWING);
  const [categoryLists, setCategoryLists] = useState(NONE_LISTED);
  const [categoriesFailed, setCategoriesFailed] = useState<string | null>(null);
  const asked = useLatest(source);
  const filters = useMemo(() => filtersFor(narrowing, sort), [narrowing, sort]);
  const key = [site, kind, query, page, JSON.stringify(filters)].join("\n");
  const listKey = `${site}\n${kind}`;
  const offered = useLoaded(() => getFiltersOffered(site, kind), {
    key: listKey,
  });
  const unpicked = offered.value
    ? query
      ? offered.value.sortWithText
      : offered.value.sortWithoutText
    : null;
  const latestKey = useLatest(key);
  const searching = !paused && site !== blockedSite;
  const answer = answered.get(key);
  const results = answer ?? shown?.hits ?? null;

  useEffect(() => {
    const known = answered.has(key);
    if (!searching || failure?.key === key) return;
    if (known && outdated !== key) return;
    let stale = false;
    const refreshed = () => setOutdated((now) => (now === key ? null : now));
    asked.current
      .search(site, kind, query, filters, page)
      .then((hits) => {
        if (stale) return;
        setAnswered((now) => new Map(now).set(key, hits));
        setShown({ key, hits });
        refreshed();
      })
      .catch((error: unknown) => {
        if (stale) return;
        if (known) {
          refreshed();
          return;
        }
        setShown(null);
        setFailure({
          key,
          message: failureText(error, UNKNOWN_FAILURE),
        });
      });
    return () => {
      stale = true;
    };
  }, [
    searching,
    site,
    kind,
    query,
    filters,
    page,
    key,
    answered,
    outdated,
    failure,
    asked,
  ]);

  useEffect(() => {
    if (categoryLists.has(listKey) || categoriesFailed === listKey) return;
    if (site === blockedSite) return;
    let stale = false;
    getContentCategories(site, kind)
      .then((list) => {
        if (!stale) setCategoryLists((now) => new Map(now).set(listKey, list));
      })
      .catch(() => {
        if (!stale) setCategoriesFailed(listKey);
      });
    return () => {
      stale = true;
    };
  }, [site, blockedSite, kind, listKey, categoryLists, categoriesFailed]);

  const setKind = useCallback((next: ContentKind) => {
    setKindState(next);
    setPage(0);
    setShown(null);
    setNarrowing(NO_NARROWING);
    setCategoriesFailed(null);
  }, []);

  const setSite = useCallback(
    (next: ContentSite) => {
      setSiteState(next);
      setPage(0);
      setShown(null);
      if (next === site) return;
      setNarrowing(NO_NARROWING);
      setCategoriesFailed(null);
    },
    [site],
  );

  const setSort = useCallback((next: ContentSort) => {
    setSortState(next);
    setPage(0);
  }, []);

  const narrow = useCallback((next: Narrowing) => {
    setNarrowing(next);
    setPage(0);
  }, []);

  const countWith = useCallback(
    (next: Narrowing) =>
      asked.current.count(site, kind, query, filtersFor(next, sort)),
    [asked, site, kind, query, sort],
  );

  const retryCategories = useCallback(() => {
    setCategoriesFailed(null);
  }, []);

  const changeText = useCallback((next: string) => {
    setText(next);
    setPage(0);
  }, []);

  const submit = useCallback(() => {
    submitQuery();
    setPage(0);
  }, [submitQuery]);

  const goTo = useCallback((next: number) => setPage(Math.max(0, next)), []);

  const dismissFailure = useCallback(() => setFailure(null), []);

  const refresh = useCallback(() => {
    const kept = latestKey.current;
    setAnswered((now) => {
      const hits = now.get(kept);
      return hits === undefined ? NONE_ANSWERED : new Map([[kept, hits]]);
    });
    setOutdated(kept);
  }, [latestKey]);

  return {
    kind,
    site,
    text,
    page,
    results,
    resultsKey: answered.has(key) ? key : (shown?.key ?? null),
    loading: searching && !answered.has(key) && failure?.key !== key,
    failure: failure?.key === key ? failure.message : null,
    sort: sort ?? answer?.sort ?? unpicked,
    categoryList: categoryLists.get(listKey) ?? null,
    categoriesFailed: categoriesFailed === listKey,
    offered: offered.value,
    narrowing,
    filterCount: activeFilters(filters),
    setKind,
    setSite,
    setSort,
    narrow,
    countWith,
    retryCategories,
    setText: changeText,
    submit,
    goTo,
    dismissFailure,
    refresh,
  };
}
