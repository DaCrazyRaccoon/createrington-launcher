import { t } from "@lingui/core/macro";
import { useCallback, useEffect, useState } from "react";
import { isFailure, type Failure } from "@/lib/failure";
import {
  listInstances,
  onInstanceGone,
  refreshed,
  type Instance,
} from "@/lib/instances";
import { getOpening, shownAfter, startView } from "@/lib/library";

export interface Instances {
  picked: Instance | null;
  startsInLibrary: boolean;
  failure: Failure | null;
  retry: () => Promise<void>;
  reload: () => Promise<void>;
  refresh: () => void;
  pick: (id: string) => Promise<Instance | null>;
}

function unlistedFailure(): Failure {
  return { kind: "unknown", message: t`Could not load the instances.` };
}

function failureOf(error: unknown): Failure {
  return isFailure(error) ? error : unlistedFailure();
}

export function useInstances(wanted: boolean): Instances {
  const [picked, setPicked] = useState<Instance | null>(null);
  const [startsInLibrary, setStartsInLibrary] = useState(true);
  const [failure, setFailure] = useState<Failure | null>(null);

  const start = useCallback(
    () =>
      Promise.all([listInstances(), getOpening()])
        .then(([instances, opening]) => {
          const view = startView(instances, opening);
          setStartsInLibrary(view?.library ?? true);
          setPicked(view?.instance ?? null);
          setFailure(view === null ? unlistedFailure() : null);
        })
        .catch((error: unknown) => setFailure(failureOf(error))),
    [],
  );

  const reload = useCallback(
    () =>
      listInstances()
        .then((instances) => {
          setPicked((shown) => shownAfter(shown, instances));
          setFailure(instances.length === 0 ? unlistedFailure() : null);
        })
        .catch((error: unknown) => setFailure(failureOf(error))),
    [],
  );

  const pick = useCallback(
    (id: string) =>
      listInstances()
        .then((instances) => {
          const wanted = instances.find((instance) => instance.id === id);
          if (!wanted) return null;
          setPicked((shown) =>
            shown?.id === id ? refreshed(shown, instances) : wanted,
          );
          return wanted;
        })
        .catch(() => null),
    [],
  );

  const refresh = useCallback(() => {
    listInstances()
      .then((instances) => setPicked((shown) => refreshed(shown, instances)))
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (wanted) void start();
  }, [wanted, start]);

  useEffect(() => onInstanceGone(() => void reload()), [reload]);

  return {
    picked,
    startsInLibrary,
    failure,
    retry: start,
    reload,
    refresh,
    pick,
  };
}
