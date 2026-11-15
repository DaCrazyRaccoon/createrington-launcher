import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  activeFilters,
  filtersFor,
  getContentCategories,
  NO_NARROWING,
  projectKey,
  type ContentCategory,
  type ContentFile,
  type ContentSite,
  type ContentSort,
  type Narrowing,
} from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import { useSearchQuery } from "@/hooks/use-search-query";
import type { InstallFailure } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import {
  addPackVersion,
  countPacks,
  getMinecraftVersions,
  newestPack,
  searchPacks,
  type PackHit,
  type PackHits,
} from "@/lib/modpacks";
import type { Narrowable } from "@/pages/modpack/contents/hooks/use-add-content";

export type PackSite = ContentSite | "createrington";

export interface AddInstance extends Narrowable {
  site: ContentSite;
  packSite: PackSite;
  text: string;
  page: number;
  results: PackHits | null;
  resultsKey: string | null;
  loading: boolean;
  failure: string | null;
  installFailure: Failed | null;
  installing: string | null;
  setPackSite: (site: PackSite) => void;
  setText: (text: string) => void;
  submit: () => void;
  goTo: (page: number) => void;
  dismissFailure: () => void;
  install: (hit: PackHit) => void;
  installFile: (hit: PackHit, file: ContentFile) => void;
}

export interface Failed {
  key: string;
  message: string;
}

interface Shown {
  key: string;
  hits: PackHits;
}

const UNKNOWN_FAILURE = "The site could not be asked.";
const ADD_FAILURE = "The modpack could not be added.";
const NONE_ANSWERED: ReadonlyMap<string, PackHits> = new Map();
const NONE_LISTED: ReadonlyMap<ContentSite, ContentCategory[]> = new Map();

function messageOf(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

function searchedSiteOf(packSite: PackSite): ContentSite {
  return packSite === "createrington" ? "modrinth" : packSite;
}

function wasCancelled(error: unknown): boolean {
  return isFailure<InstallFailure>(error) && error.kind === "cancelled";
}

export function useAddInstance(
  onCreated: (instance: Instance) => Promise<void>,
  firstSite: PackSite,
  blockedSite: ContentSite | null,
): AddInstance {
  const [packSite, setPackSiteState] = useState<PackSite>(firstSite);
  const [text, setText] = useState("");
  const { query, submit: submitQuery } = useSearchQuery(text);
  const [page, setPage] = useState(0);
  const [answered, setAnswered] = useState(NONE_ANSWERED);
  const [shown, setShown] = useState<Shown | null>(null);
  const [searchFailure, setSearchFailure] = useState<Failed | null>(null);
  const [installFailure, setInstallFailure] = useState<Failed | null>(null);
  const [installing, setInstalling] = useState<string | null>(null);
  const [sort, setSortState] = useState<ContentSort | null>(null);
  const [narrowing, setNarrowing] = useState(NO_NARROWING);
  const [categoryLists, setCategoryLists] = useState(NONE_LISTED);
  const [categoriesFailed, setCategoriesFailed] = useState<ContentSite | null>(
    null,
  );
  const [minecraftVersions, setMinecraftVersions] = useState<string[] | null>(
    null,
  );
  const mounted = useRef(true);
  const site = searchedSiteOf(packSite);
  const searching = packSite !== "createrington" && packSite !== blockedSite;
  const filters = useMemo(
    () => filtersFor(narrowing, sort, site, "modpack"),
    [narrowing, sort, site],
  );
  const key = [site, query, page, JSON.stringify(filters)].join("\n");

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!searching || answered.has(key) || searchFailure?.key === key) return;
    let stale = false;
    searchPacks(site, query, filters, page)
      .then((hits) => {
        if (stale) return;
        setAnswered((now) => new Map(now).set(key, hits));
        setShown({ key, hits });
      })
      .catch((error: unknown) => {
        if (stale) return;
        setShown(null);
        setSearchFailure({ key, message: messageOf(error, UNKNOWN_FAILURE) });
      });
    return () => {
      stale = true;
    };
  }, [searching, site, query, filters, page, key, answered, searchFailure]);

  useEffect(() => {
    if (categoryLists.has(site) || categoriesFailed === site) return;
    if (site === blockedSite) return;
    let stale = false;
    getContentCategories(site, "modpack")
      .then((list) => {
        if (!stale) setCategoryLists((now) => new Map(now).set(site, list));
      })
      .catch(() => {
        if (!stale) setCategoriesFailed(site);
      });
    return () => {
      stale = true;
    };
  }, [site, blockedSite, categoryLists, categoriesFailed]);

  useEffect(() => {
    let stale = false;
    getMinecraftVersions()
      .then((versions) => {
        if (!stale) setMinecraftVersions(versions);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, []);

  const setPackSite = useCallback(
    (next: PackSite) => {
      setPackSiteState(next);
      setPage(0);
      setShown(null);
      if (searchedSiteOf(next) === site) return;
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
      countPacks(site, query, filtersFor(next, sort, site, "modpack")),
    [site, query, sort],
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

  const dismissFailure = useCallback(() => {
    setInstallFailure(null);
    setSearchFailure(null);
  }, []);

  const add = useCallback(
    (key: string, versionId: Promise<string>) => {
      setInstalling(key);
      setInstallFailure(null);
      versionId
        .then((id) => addPackVersion(site, id))
        .then((instance) => onCreated(instance))
        .catch((error: unknown) => {
          if (mounted.current && !wasCancelled(error)) {
            setInstallFailure({ key, message: messageOf(error, ADD_FAILURE) });
          }
        })
        .finally(() => {
          if (mounted.current) setInstalling(null);
        });
    },
    [site, onCreated],
  );

  const install = useCallback(
    (hit: PackHit) => {
      const newest = newestPack(
        site,
        hit.id,
        narrowing.loader,
        narrowing.minecraftVersion,
      ).then((file) => file.id);
      add(projectKey(hit), newest);
    },
    [site, narrowing, add],
  );

  const installFile = useCallback(
    (hit: PackHit, file: ContentFile) => {
      add(projectKey(hit), Promise.resolve(file.id));
    },
    [add],
  );

  const results = answered.get(key) ?? shown?.hits ?? null;

  return {
    kind: "modpack",
    site,
    packSite,
    text,
    page,
    results,
    resultsKey: answered.has(key) ? key : (shown?.key ?? null),
    target: null,
    minecraftVersions,
    loading: searching && !answered.has(key) && searchFailure?.key !== key,
    failure: searchFailure?.key === key ? searchFailure.message : null,
    installFailure,
    installing,
    sort: sort ?? (query || site === "curseforge" ? "relevance" : "downloads"),
    categoryList: categoryLists.get(site) ?? null,
    categoriesFailed: categoriesFailed === site,
    narrowing,
    filterCount: activeFilters(filters),
    setSort,
    narrow,
    countWith,
    retryCategories,
    setPackSite,
    setText: changeText,
    submit,
    goTo,
    dismissFailure,
    install,
    installFile,
  };
}
