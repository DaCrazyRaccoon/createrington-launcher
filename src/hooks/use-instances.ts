import { useCallback, useEffect, useState } from "react";
import { listInstances, onInstanceGone, type Instance } from "../lib/instances";

export interface Instances {
  picked: Instance | null;
  failed: boolean;
  reload: () => Promise<Instance | null>;
}

export function useInstances(wanted: boolean): Instances {
  const [picked, setPicked] = useState<Instance | null>(null);
  const [failed, setFailed] = useState(false);

  const reload = useCallback(
    () =>
      listInstances()
        .then((instances) => {
          const first = instances[0] ?? null;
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

  useEffect(() => {
    if (wanted) void reload();
  }, [wanted, reload]);

  useEffect(() => onInstanceGone(() => void reload()), [reload]);

  return { picked, failed, reload };
}
