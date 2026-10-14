import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  CATEGORIES_MAX,
  getContentCategories,
  installContent,
  planContent,
  planContentFile,
  projectDownloadOf,
  projectKey,
  searchContent,
  updateContent,
  type ContentCategory,
  type ContentEnvironment,
  type ContentFile,
  type ContentFilters,
  type ContentHit,
  type ContentHits,
  type ContentKind,
  type ContentPlan,
  type ContentSite,
  type ContentSort,
} from "../lib/contents";
import { isFailure } from "../lib/failure";

export interface Confirmation {
  plan: ContentPlan;
  chosen: ReadonlySet<string>;
  standsFor: string | null;
}

interface Manual {
  key: string;
  plan: ContentPlan;
}

export interface AddContent {
  kind: ContentKind;
  site: ContentSite;
  text: string;
  page: number;
  results: ContentHits | null;
  resultsKey: string | null;
  loading: boolean;
  failure: string | null;
  planning: string | null;
  installing: string | null;
  installedNow: ReadonlySet<string>;
  manual: ContentPlan | null;
  confirmation: Confirmation | null;
  sort: ContentSort;
  categoryList: ContentCategory[] | null;
  categoriesFailed: boolean;
  picked: ReadonlySet<string>;
  pickedFull: boolean;
  environment: ContentEnvironment | null;
  environmentOn: boolean;
  filterCount: number;
  setSort: (sort: ContentSort) => void;
  toggleCategory: (id: string) => void;
  setEnvironment: (environment: ContentEnvironment | null) => void;
  retryCategories: () => void;
  clearFilters: () => void;
  setKind: (kind: ContentKind) => void;
  setSite: (site: ContentSite) => void;
  setText: (text: string) => void;
  submit: () => void;
  goTo: (page: number) => void;
  dismissFailure: () => void;
  install: (hit: ContentHit) => void;
  installFile: (hit: ContentHit, file: ContentFile) => void;
  toggle: (projectId: string) => void;
  cancelConfirmation: () => void;
  confirmInstall: () => void;
  closeManual: () => void;
  installElsewhere: (file: ContentFile) => void;
}

interface Failed {
  key: string;
  message: string;
}

interface Shown {
  key: string;
  hits: ContentHits;
}

const TYPING_PAUSE_MS = 300;
const UNKNOWN_FAILURE = "The site could not be asked.";
const INSTALL_FAILURE = "The content could not be installed.";
const NONE_INSTALLED: ReadonlySet<string> = new Set();
const NONE_ANSWERED: ReadonlyMap<string, ContentHits> = new Map();
const NONE_LISTED: ReadonlyMap<string, ContentCategory[]> = new Map();
const NONE_PICKED: readonly string[] = [];

function messageOf(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

function requiredInstalls(plan: ContentPlan): string[] {
  return plan.dependencies
    .filter(
      (dependency) => dependency.state === "install" && dependency.required,
    )
    .map((dependency) => dependency.projectId);
}

function hasChoices(plan: ContentPlan): boolean {
  return plan.dependencies.some((dependency) => dependency.state !== "present");
}

export function useAddContent(
  instance: string,
  firstKind: ContentKind,
  track: <T>(operation: Promise<T>) => Promise<T>,
  onStart: () => void,
  onLostFailure: (message: string) => void,
  contents: unknown,
  onReload: () => void,
): AddContent {
  const mounted = useRef(true);
  const [kind, setKindState] = useState<ContentKind>(firstKind);
  const [site, setSiteState] = useState<ContentSite>("curseforge");
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const [answered, setAnswered] =
    useState<ReadonlyMap<string, ContentHits>>(NONE_ANSWERED);
  const [outdated, setOutdated] = useState<string | null>(null);
  const [shown, setShown] = useState<Shown | null>(null);
  const [searchFailure, setSearchFailure] = useState<Failed | null>(null);
  const [actionFailure, setActionFailure] = useState<string | null>(null);
  const [planning, setPlanning] = useState<string | null>(null);
  const [installing, setInstalling] = useState<string | null>(null);
  const [installedNow, setInstalledNow] = useState(NONE_INSTALLED);
  const [manual, setManual] = useState<Manual | null>(null);
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const [listed, setListed] = useState(contents);
  const [awaitsList, setAwaitsList] = useState(false);
  const [sort, setSortState] = useState<ContentSort | null>(null);
  const [categories, setCategories] = useState(NONE_PICKED);
  const [environment, setEnvironmentState] =
    useState<ContentEnvironment | null>(null);
  const [categoryLists, setCategoryLists] = useState(NONE_LISTED);
  const [categoriesFailed, setCategoriesFailed] = useState<string | null>(null);
  const plans = useRef(0);
  const environmentOn = site === "modrinth" && kind === "mod";
  const filters = useMemo<ContentFilters>(
    () => ({
      categories: [...categories],
      sort,
      environment: environmentOn ? environment : null,
    }),
    [categories, sort, environment, environmentOn],
  );
  const key = [site, kind, query, page, JSON.stringify(filters)].join("\n");
  const listKey = `${site}\n${kind}`;
  const shownKey = useRef(key);

  if (contents !== listed) {
    setListed(contents);
    if (awaitsList) {
      setAwaitsList(false);
      setOutdated(key);
    }
  }

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    shownKey.current = key;
  });

  useEffect(() => {
    const timer = setTimeout(() => setQuery(text.trim()), TYPING_PAUSE_MS);
    return () => clearTimeout(timer);
  }, [text]);

  useEffect(() => {
    const known = answered.has(key);
    if ((known && outdated !== key) || searchFailure?.key === key) return;
    let stale = false;
    const refreshed = () => setOutdated((now) => (now === key ? null : now));
    searchContent(instance, site, kind, query, filters, page)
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
        setSearchFailure({ key, message: messageOf(error, UNKNOWN_FAILURE) });
      });
    return () => {
      stale = true;
    };
  }, [
    instance,
    site,
    kind,
    query,
    filters,
    page,
    key,
    answered,
    outdated,
    searchFailure,
  ]);

  useEffect(() => {
    if (categoryLists.has(listKey) || categoriesFailed === listKey) return;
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
  }, [site, kind, listKey, categoryLists, categoriesFailed]);

  const resetFilters = useCallback(() => {
    setCategories(NONE_PICKED);
    setEnvironmentState(null);
    setCategoriesFailed(null);
  }, []);

  const setKind = useCallback(
    (next: ContentKind) => {
      setKindState(next);
      setPage(0);
      setShown(null);
      resetFilters();
    },
    [resetFilters],
  );

  const setSite = useCallback(
    (next: ContentSite) => {
      setSiteState(next);
      setPage(0);
      setShown(null);
      resetFilters();
    },
    [resetFilters],
  );

  const setSort = useCallback((next: ContentSort) => {
    setSortState(next);
    setPage(0);
  }, []);

  const toggleCategory = useCallback((id: string) => {
    setCategories((now) =>
      now.includes(id)
        ? now.filter((picked) => picked !== id)
        : now.length < CATEGORIES_MAX
          ? [...now, id]
          : now,
    );
    setPage(0);
  }, []);

  const setEnvironment = useCallback((next: ContentEnvironment | null) => {
    setEnvironmentState(next);
    setPage(0);
  }, []);

  const retryCategories = useCallback(() => {
    setCategoriesFailed(null);
  }, []);

  const clearFilters = useCallback(() => {
    setCategories(NONE_PICKED);
    setEnvironmentState(null);
    setPage(0);
  }, []);

  const changeText = useCallback((next: string) => {
    setText(next);
    setPage(0);
  }, []);

  const submit = useCallback(() => {
    setQuery(text.trim());
    setPage(0);
  }, [text]);

  const goTo = useCallback((next: number) => setPage(Math.max(0, next)), []);

  const dismissFailure = useCallback(() => {
    setActionFailure(null);
    setSearchFailure(null);
  }, []);

  const run = useCallback(
    (keys: string[], operation: Promise<unknown>) => {
      setConfirmation(null);
      setInstalling(keys[0]);
      onStart();
      track(operation)
        .then(() => {
          const kept = shownKey.current;
          setInstalledNow((now) => new Set([...now, ...keys]));
          setAnswered((now) => {
            const hits = now.get(kept);
            return hits ? new Map([[kept, hits]]) : NONE_ANSWERED;
          });
          setOutdated(kept);
        })
        .catch((error: unknown) => {
          if (isFailure(error) && error.kind === "cancelled") return;
          const message = messageOf(error, INSTALL_FAILURE);
          if (mounted.current) setActionFailure(message);
          else onLostFailure(message);
        })
        .finally(() => setInstalling(null));
    },
    [track, onStart, onLostFailure],
  );

  const start = useCallback(
    (plan: ContentPlan, chosen: string[], standsFor: string | null) => {
      const keys = [
        ...(standsFor ? [standsFor] : []),
        projectKey(plan.project),
        ...chosen.map((id) => projectKey({ source: plan.file.source, id })),
      ];
      const action = plan.replaces ? "update" : "install";
      run(
        keys,
        installContent(
          instance,
          plan.file.source,
          plan.file.id,
          chosen,
          projectDownloadOf(plan.project, plan.file, action),
        ),
      );
    },
    [instance, run],
  );

  const ask = useCallback(
    (
      key: string,
      planned: Promise<ContentPlan>,
      standsFor: string | null = null,
    ) => {
      const request = ++plans.current;
      setPlanning(key);
      planned
        .then((plan) => {
          if (plans.current !== request) return;
          setPlanning(null);
          if (!plan.file.download.url) {
            setManual({ key, plan });
            return;
          }
          if (!hasChoices(plan)) {
            start(plan, [], standsFor);
            return;
          }
          setConfirmation({
            plan,
            chosen: new Set(requiredInstalls(plan)),
            standsFor,
          });
        })
        .catch((error: unknown) => {
          if (plans.current !== request) return;
          setPlanning(null);
          setActionFailure(messageOf(error, UNKNOWN_FAILURE));
        });
    },
    [start],
  );

  const install = useCallback(
    (hit: ContentHit) => {
      ask(projectKey(hit), planContent(instance, hit.source, hit.id));
    },
    [instance, ask],
  );

  const installFile = useCallback(
    (hit: ContentHit, file: ContentFile) => {
      const key = projectKey(hit);
      if (file.download.url && (hit.installed || installedNow.has(key))) {
        run(
          [key],
          updateContent(
            instance,
            file.source,
            file.id,
            projectDownloadOf(hit, file, "update"),
          ),
        );
        return;
      }
      ask(key, planContentFile(instance, file.source, file.id));
    },
    [instance, installedNow, run, ask],
  );

  const toggle = useCallback((projectId: string) => {
    setConfirmation((now) => {
      if (!now) return now;
      const chosen = new Set(now.chosen);
      if (chosen.has(projectId)) chosen.delete(projectId);
      else chosen.add(projectId);
      return { ...now, chosen };
    });
  }, []);

  const cancelConfirmation = useCallback(() => setConfirmation(null), []);

  const confirmInstall = useCallback(() => {
    if (!confirmation) return;
    start(confirmation.plan, [...confirmation.chosen], confirmation.standsFor);
  }, [confirmation, start]);

  const closeManual = useCallback(() => {
    setManual(null);
    setAwaitsList(true);
    onReload();
  }, [onReload]);

  const installElsewhere = useCallback(
    (file: ContentFile) => {
      if (!manual) return;
      setManual(null);
      ask(
        manual.key,
        planContentFile(instance, file.source, file.id),
        manual.key,
      );
    },
    [instance, manual, ask],
  );

  return {
    kind,
    site,
    text,
    page,
    results: answered.get(key) ?? shown?.hits ?? null,
    resultsKey: answered.has(key) ? key : (shown?.key ?? null),
    loading: !answered.has(key) && searchFailure?.key !== key,
    failure:
      actionFailure ??
      (searchFailure?.key === key ? searchFailure.message : null),
    planning,
    installing,
    installedNow,
    manual: manual?.plan ?? null,
    confirmation,
    sort: sort ?? (query || site === "curseforge" ? "relevance" : "downloads"),
    categoryList: categoryLists.get(listKey) ?? null,
    categoriesFailed: categoriesFailed === listKey,
    picked: new Set(categories),
    pickedFull: categories.length >= CATEGORIES_MAX,
    environment: environmentOn ? environment : null,
    environmentOn,
    filterCount:
      categories.length + (environmentOn && environment !== null ? 1 : 0),
    setSort,
    toggleCategory,
    setEnvironment,
    retryCategories,
    clearFilters,
    setKind,
    setSite,
    setText: changeText,
    submit,
    goTo,
    dismissFailure,
    install,
    installFile,
    toggle,
    cancelConfirmation,
    confirmInstall,
    closeManual,
    installElsewhere,
  };
}
