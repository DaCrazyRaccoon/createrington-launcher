import { useEffect, useRef, useState } from "react";
import {
  clearCurseforgeKey,
  getCurseforgeKeyStatus,
  setCurseforgeKey,
  type CurseforgeKeyStatus,
} from "../lib/curseforge";
import { isFailure } from "../lib/failure";

const FAILED = "The key could not be changed";

export interface CurseforgeKey {
  status: CurseforgeKeyStatus | null;
  busy: boolean;
  failure: string | null;
  save: (key: string) => Promise<boolean>;
  remove: () => Promise<boolean>;
}

export function useCurseforgeKey(): CurseforgeKey {
  const [status, setStatus] = useState<CurseforgeKeyStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const request = useRef(0);

  useEffect(() => {
    let live = true;
    getCurseforgeKeyStatus()
      .then((loaded) => {
        if (live) setStatus(loaded);
      })
      .catch(() => {
        if (live) setStatus("none");
      });
    return () => {
      live = false;
    };
  }, []);

  function change(run: () => Promise<CurseforgeKeyStatus>): Promise<boolean> {
    const current = ++request.current;
    setBusy(true);
    setFailure(null);
    return run()
      .then((next) => {
        if (current !== request.current) return false;
        setStatus(next);
        return true;
      })
      .catch((error: unknown) => {
        if (current !== request.current) return false;
        setFailure(isFailure(error) ? error.message : FAILED);
        return false;
      })
      .finally(() => {
        if (current === request.current) setBusy(false);
      });
  }

  return {
    status,
    busy,
    failure,
    save(key) {
      return change(() => setCurseforgeKey(key));
    },
    remove() {
      return change(clearCurseforgeKey);
    },
  };
}
