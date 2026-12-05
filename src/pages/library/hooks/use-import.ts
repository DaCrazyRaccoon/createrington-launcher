import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { i18n } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import { failureText } from "@/lib/failure";
import {
  foundMatches,
  getHoldings,
  getImportSizes,
  OTHER_LAUNCHERS,
  scanLauncher,
  startImport,
  tickedAtFirst,
  type FoundInstance,
  type ImportHolding,
  type ImportKind,
  type ImportSize,
  type ImportStarted,
  type LauncherScan,
  type OtherLauncher,
} from "@/lib/importing";

export type ImportSource = OtherLauncher | "file";

type Scanned = LauncherScan | "failed";

export interface Importing {
  source: ImportSource | null;
  scans: Partial<Record<OtherLauncher, Scanned>>;
  shown: FoundInstance[] | null;
  query: string;
  picked: FoundInstance | null;
  holdings: ImportHolding[] | null;
  sizes: ImportSize[] | null;
  ticked: Set<ImportKind>;
  starting: boolean;
  failure: string | null;
  setSource: (source: ImportSource) => void;
  setQuery: (query: string) => void;
  pick: (found: FoundInstance) => void;
  back: () => void;
  toggle: (kind: ImportKind) => void;
  start: (replaces: string | null) => void;
  dismissFailure: () => void;
}

const SCAN_FAILED = msg`Could not load the instances.`;
const HOLDINGS_FAILED = msg`Could not load the instance.`;
const START_FAILED = msg`Could not start the import.`;

function newestLauncher(
  scans: Partial<Record<OtherLauncher, Scanned>>,
): OtherLauncher | null {
  let newest: { launcher: OtherLauncher; played: number } | null = null;
  for (const { id } of OTHER_LAUNCHERS) {
    const scan = scans[id];
    if (!scan || scan === "failed" || scan.found.length === 0) continue;
    const played = scan.found[0].lastPlayed ?? 0;
    if (newest === null || played > newest.played) {
      newest = { launcher: id, played };
    }
  }
  return newest?.launcher ?? null;
}

export function useImport(
  active: boolean,
  onImported: (started: ImportStarted) => Promise<void>,
): Importing {
  const [chosen, setChosen] = useState<ImportSource | null>(null);
  const [scans, setScans] = useState<Partial<Record<OtherLauncher, Scanned>>>(
    {},
  );
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState<FoundInstance | null>(null);
  const [holdings, setHoldings] = useState<ImportHolding[] | null>(null);
  const [sizes, setSizes] = useState<ImportSize[] | null>(null);
  const [ticked, setTicked] = useState<Set<ImportKind>>(new Set());
  const [starting, setStarting] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const picks = useRef(0);
  const scanned = useRef(false);

  useEffect(() => {
    if (!active || scanned.current) return;
    scanned.current = true;
    for (const { id } of OTHER_LAUNCHERS) {
      scanLauncher(id)
        .then((scan) => setScans((now) => ({ ...now, [id]: scan })))
        .catch(() => setScans((now) => ({ ...now, [id]: "failed" })));
    }
  }, [active]);

  const allScanned = OTHER_LAUNCHERS.every(({ id }) => scans[id] !== undefined);
  const source: ImportSource | null =
    chosen ?? (allScanned ? (newestLauncher(scans) ?? "file") : null);

  const shown = useMemo(() => {
    if (source === null || source === "file") return null;
    const scan = scans[source];
    if (!scan || scan === "failed") return null;
    return scan.found.filter((found) => foundMatches(found, query));
  }, [scans, source, query]);

  const setSource = useCallback((next: ImportSource) => {
    setChosen(next);
    setQuery("");
    setFailure(null);
  }, []);

  const pick = useCallback((found: FoundInstance) => {
    const at = ++picks.current;
    setPicked(found);
    setHoldings(null);
    setSizes(null);
    setTicked(new Set());
    setFailure(null);
    getHoldings(found)
      .then((held) => {
        if (picks.current !== at) return;
        setHoldings(held);
        setTicked(tickedAtFirst(held));
        return getImportSizes(found).then((measured) => {
          if (picks.current === at) setSizes(measured);
        });
      })
      .catch((error: unknown) => {
        if (picks.current === at)
          setFailure(failureText(error, i18n._(HOLDINGS_FAILED)));
      });
  }, []);

  const back = useCallback(() => {
    picks.current += 1;
    setPicked(null);
    setHoldings(null);
    setSizes(null);
    setFailure(null);
  }, []);

  const toggle = useCallback((kind: ImportKind) => {
    setTicked((now) => {
      const next = new Set(now);
      if (next.has(kind)) next.delete(kind);
      else next.add(kind);
      return next;
    });
  }, []);

  const start = useCallback(
    (replaces: string | null) => {
      if (!picked || starting) return;
      setStarting(true);
      setFailure(null);
      startImport(picked, [...ticked], replaces)
        .then((started) => onImported(started))
        .catch((error: unknown) =>
          setFailure(failureText(error, i18n._(START_FAILED))),
        )
        .finally(() => setStarting(false));
    },
    [picked, starting, ticked, onImported],
  );

  const dismissFailure = useCallback(() => setFailure(null), []);

  const scanFailure =
    source !== null && source !== "file" && scans[source] === "failed"
      ? i18n._(SCAN_FAILED)
      : null;

  return {
    source,
    scans,
    shown,
    query,
    picked,
    holdings,
    sizes,
    ticked,
    starting,
    failure: failure ?? scanFailure,
    setSource,
    setQuery,
    pick,
    back,
    toggle,
    start,
    dismissFailure,
  };
}
