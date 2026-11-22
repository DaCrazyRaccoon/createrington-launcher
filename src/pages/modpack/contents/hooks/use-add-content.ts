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
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";

export interface Confirmation {
  plan: ContentPlan;
  chosen: ReadonlySet<string>;
  standsFor: string | null;
}

export type AddStep =
  | { kind: "idle" }
  | { kind: "planning"; key: string }
  | ({ kind: "confirming" } & Confirmation)
  | { kind: "manual"; key: string; plan: ContentPlan }
  | { kind: "installing"; key: string };

export interface AddContentInput {
  instance: string;
  firstKind: ContentKind;
  firstSite: ContentSite;
  blockedSite: ContentSite | null;
  contents: Pick<Contents, "items" | "reload">;
  track: ContentActions["track"];
  onStart: () => void;
  onLostFailure: (message: string) => void;
}

export interface AddContent
  extends Omit<SiteSearch<ContentHits>, "refresh">, Narrowable {
  step: AddStep;
  busy: boolean;
  installedNow: ReadonlySet<string>;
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
const IDLE: AddStep = { kind: "idle" };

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

function isBusy(step: AddStep): step is Extract<AddStep, { key: string }> {
  return step.kind === "planning" || step.kind === "installing";
}

export function isBusyWith(step: AddStep, key: string): boolean {
  return isBusy(step) && step.key === key;
}

export function useAddContent({
  instance,
  firstKind,
  firstSite,
  blockedSite,
  contents,
  track,
  onStart,
  onLostFailure,
}: AddContentInput): AddContent {
  const { items, reload } = contents;
  const mounted = useRef(true);
  const source = useMemo(() => searchOfInstance(instance), [instance]);
  const search = useSiteSearch(source, { firstSite, firstKind, blockedSite });
  const { refresh, dismissFailure: dismissSearchFailure } = search;
  const [actionFailure, setActionFailure] = useState<string | null>(null);
  const [step, setStep] = useState(IDLE);
  const [installedNow, setInstalledNow] = useState(NONE_INSTALLED);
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
  }, [items, refresh]);

  const dismissFailure = useCallback(() => {
    setActionFailure(null);
    dismissSearchFailure();
  }, [dismissSearchFailure]);

  const run = useCallback(
    (keys: string[], operation: Promise<unknown>) => {
      const installing: AddStep = { kind: "installing", key: keys[0] };
      setStep(installing);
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
        .finally(() => setStep((now) => (now === installing ? IDLE : now)));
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
      setStep({ kind: "planning", key });
      planned
        .then((plan) => {
          if (plans.current !== request) return;
          if (!plan.file.download.url) {
            setStep({ kind: "manual", key, plan });
            return;
          }
          if (!hasChoices(plan)) {
            start(plan, [], standsFor);
            return;
          }
          setStep({
            kind: "confirming",
            plan,
            chosen: new Set(requiredInstalls(plan)),
            standsFor,
          });
        })
        .catch((error: unknown) => {
          if (plans.current !== request) return;
          setStep(IDLE);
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
    setStep((now) => {
      if (now.kind !== "confirming") return now;
      const chosen = new Set(now.chosen);
      if (chosen.has(projectId)) chosen.delete(projectId);
      else chosen.add(projectId);
      return { ...now, chosen };
    });
  }, []);

  const cancelConfirmation = useCallback(
    () => setStep((now) => (now.kind === "confirming" ? IDLE : now)),
    [],
  );

  const confirmInstall = useCallback(() => {
    if (step.kind !== "confirming") return;
    start(step.plan, [...step.chosen], step.standsFor);
  }, [step, start]);

  const closeManual = useCallback(() => {
    setStep((now) => (now.kind === "manual" ? IDLE : now));
    awaitsList.current = true;
    reload();
  }, [reload]);

  const installElsewhere = useCallback(
    (file: ContentFile) => {
      if (step.kind !== "manual") return;
      ask(step.key, planContentFile(instance, file.source, file.id), step.key);
    },
    [instance, step, ask],
  );

  return {
    ...search,
    target: search.results?.target ?? null,
    minecraftVersions: null,
    failure: actionFailure ?? search.failure,
    step,
    busy: isBusy(step),
    installedNow,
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
