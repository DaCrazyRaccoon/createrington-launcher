import { useEffect, useState } from "react";
import type { Membership } from "@/lib/auth";
import {
  getCurseforgeAccess,
  onCurseforgeKeyChange,
  type CurseforgeAccess,
} from "@/lib/curseforge";

export function useCurseforgeAccess(
  membership: Membership,
): CurseforgeAccess | null {
  const [access, setAccess] = useState<CurseforgeAccess | null>(null);
  const [keyRound, setKeyRound] = useState(0);

  useEffect(
    () => onCurseforgeKeyChange(() => setKeyRound((round) => round + 1)),
    [],
  );

  useEffect(() => {
    let stale = false;
    getCurseforgeAccess()
      .then((answer) => {
        if (!stale) setAccess(answer);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [membership, keyRound]);

  return access;
}
