import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  installContent,
  planContent,
  planContentFile,
  projectDownloadOf,
  projectKey,
  searchOfInstance,
  updateContent,
  type ContentFile,
  type ContentHit,
  type ContentHits,
  type ContentKind,
  type ContentPlan,
  type ContentSite,
} from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import {
  useSiteSearch,
  type Narrowable,
  type SiteSearch,
} from "@/hooks/use-site-search";

export interface Confirmation {
  plan: ContentPlan;
  chosen: ReadonlySet<string>;
  standsFor: string | null;
}

interface Manual {
  key: string;
  plan: ContentPlan;
}

export interface AddContent
  extends Omit<SiteSearch<ContentHits>, "refresh">, Narrowable {
  planning: string | null;
  installing: string | null;
  installedNow: ReadonlySet<string>;
  manual: ContentPlan | null;
  confirmation: Confirmation | null;
  install: (hit: ContentHit) => void;
  installFile: (hit: ContentHit, file: ContentFile) => void;
  toggle: (projectId: string) => void;
  cancelConfirmation: () => void;
  confirmInstall: () => void;
  closeManual: () => void;
  installElsewhere: (file: ContentFile) => void;
}

const UNKNOWN_FAILURE = "The site could not be asked.";
const INSTALL_FAILURE = "The content could not be installed.";
const NONE_INSTALLED: ReadonlySet<string> = new Set();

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
  firstSite: ContentSite,
  blockedSite: ContentSite | null,
  track: <T>(operation: Promise<T>) => Promise<T>,
  onStart: () => void,
  onLostFailure: (message: string) => void,
  contents: unknown,
  onReload: () => void,
): AddContent {
  const mounted = useRef(true);
  const source = useMemo(() => searchOfInstance(instance), [instance]);
  const search = useSiteSearch(source, { firstSite, firstKind, blockedSite });
  const { refresh, dismissFailure: dismissSearchFailure } = search;
  const [actionFailure, setActionFailure] = useState<string | null>(null);
  const [planning, setPlanning] = useState<string | null>(null);
  const [installing, setInstalling] = useState<string | null>(null);
  const [installedNow, setInstalledNow] = useState(NONE_INSTALLED);
  const [manual, setManual] = useState<Manual | null>(null);
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const awaitsList = useRef(false);
  const plans = useRef(0);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!awaitsList.current) return;
    awaitsList.current = false;
    refresh();
  }, [contents, refresh]);

  const dismissFailure = useCallback(() => {
    setActionFailure(null);
    dismissSearchFailure();
  }, [dismissSearchFailure]);

  const run = useCallback(
    (keys: string[], operation: Promise<unknown>) => {
      setConfirmation(null);
      setInstalling(keys[0]);
      onStart();
      track(operation)
        .then(() => {
          setInstalledNow((now) => new Set([...now, ...keys]));
          refresh();
        })
        .catch((error: unknown) => {
          if (isFailure(error) && error.kind === "cancelled") return;
          const message = messageOf(error, INSTALL_FAILURE);
          if (mounted.current) setActionFailure(message);
          else onLostFailure(message);
        })
        .finally(() => setInstalling(null));
    },
    [track, onStart, onLostFailure, refresh],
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
    awaitsList.current = true;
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
    ...search,
    target: search.results?.target ?? null,
    minecraftVersions: null,
    failure: actionFailure ?? search.failure,
    planning,
    installing,
    installedNow,
    manual: manual?.plan ?? null,
    confirmation,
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
