import { useCallback, useEffect, useState } from "react";
import {
  listInstances,
  onInstanceGone,
  refreshed,
  type Instance,
} from "@/lib/instances";
import { byName, getLastView, startView } from "@/lib/library";

export interface Instances {
  picked: Instance | null;
  startsInLibrary: boolean;
  failed: boolean;
  reload: () => Promise<Instance | null>;
  refresh: () => void;
  pick: (id: string) => Promise<Instance | null>;
}

export function useInstances(wanted: boolean): Instances {
  const [picked, setPicked] = useState<Instance | null>(null);
  const [startsInLibrary, setStartsInLibrary] = useState(true);
  const [failed, setFailed] = useState(false);

  const start = useCallback(
    () =>
      Promise.all([listInstances(), getLastView()])
        .then(([instances, last]) => {
          const view = startView(instances, last);
          setStartsInLibrary(view?.library ?? true);
          setPicked(view?.instance ?? null);
          setFailed(view === null);
        })
        .catch(() => setFailed(true)),
    [],
  );

  const reload = useCallback(
    () =>
      listInstances()
        .then((instances) => {
          const first = byName(instances)[0] ?? null;
          setPicked(first);
          setFailed(first === null);
          return first;
        })
        .catch(() => {
          setFailed(true);
          return null;
        }),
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

  return { picked, startsInLibrary, failed, reload, refresh, pick };
}
