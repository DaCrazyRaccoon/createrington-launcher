import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { i18n } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import {
  createCustomInstance,
  customGameName,
  getLoaderVersions,
  type LoaderVersion,
} from "@/lib/custom";
import { failureText } from "@/lib/failure";
import type { LoaderKind } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import { getMinecraftVersions } from "@/lib/modpacks";

export interface CustomInstance {
  name: string;
  gameName: string;
  minecraftVersion: string | null;
  minecraftVersions: string[] | null;
  minecraftVersionsFailed: boolean;
  loader: LoaderKind | null;
  loaderVersion: string | null;
  loaderVersions: LoaderVersion[] | null;
  loaderVersionsFailed: boolean;
  ready: boolean;
  creating: boolean;
  failure: string | null;
  setName: (name: string) => void;
  setMinecraftVersion: (version: string) => void;
  setLoader: (loader: LoaderKind | null) => void;
  setLoaderVersion: (version: string) => void;
  retryVersions: () => void;
  create: () => void;
  dismissFailure: () => void;
}

const CREATE_FAILURE = msg`Could not create the instance.`;
const NONE_ANSWERED: ReadonlyMap<string, LoaderVersion[]> = new Map();

function keyOf(loader: LoaderKind, minecraftVersion: string): string {
  return `${loader}\n${minecraftVersion}`;
}

export function useCustomInstance(
  active: boolean,
  onCreated: (instance: Instance) => Promise<void>,
): CustomInstance {
  const [name, setName] = useState("");
  const [pickedMinecraft, setPickedMinecraft] = useState<string | null>(null);
  const [minecraftVersions, setMinecraftVersions] = useState<string[] | null>(
    null,
  );
  const [minecraftVersionsFailed, setMinecraftVersionsFailed] = useState(false);
  const [loader, setLoaderState] = useState<LoaderKind | null>(null);
  const [pickedLoaderVersion, setPickedLoaderVersion] = useState<string | null>(
    null,
  );
  const [answered, setAnswered] = useState(NONE_ANSWERED);
  const [failedKey, setFailedKey] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  const [creating, setCreating] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const mounted = useRef(true);

  const minecraftVersion = pickedMinecraft ?? minecraftVersions?.[0] ?? null;
  const key =
    loader && minecraftVersion ? keyOf(loader, minecraftVersion) : null;
  const loaderVersions = key ? (answered.get(key) ?? null) : null;
  const loaderVersionsFailed = key !== null && failedKey === key;
  const loaderVersion = loader
    ? (pickedLoaderVersion ?? loaderVersions?.[0]?.version ?? null)
    : null;

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!active || minecraftVersions !== null || minecraftVersionsFailed) {
      return;
    }
    let stale = false;
    getMinecraftVersions()
      .then((versions) => {
        if (!stale) setMinecraftVersions(versions);
      })
      .catch(() => {
        if (!stale) setMinecraftVersionsFailed(true);
      });
    return () => {
      stale = true;
    };
  }, [active, minecraftVersions, minecraftVersionsFailed, round]);

  useEffect(() => {
    if (!active || !loader || !minecraftVersion || !key) return;
    if (answered.has(key) || failedKey === key) return;
    let stale = false;
    getLoaderVersions(loader, minecraftVersion)
      .then((versions) => {
        if (stale) return;
        setAnswered((now) => new Map(now).set(key, versions));
      })
      .catch(() => {
        if (!stale) setFailedKey(key);
      });
    return () => {
      stale = true;
    };
  }, [active, loader, minecraftVersion, key, answered, failedKey, round]);

  const setMinecraftVersion = useCallback((version: string) => {
    setPickedMinecraft(version);
    setPickedLoaderVersion(null);
  }, []);

  const setLoader = useCallback((next: LoaderKind | null) => {
    setLoaderState(next);
    setPickedLoaderVersion(null);
  }, []);

  const retryVersions = useCallback(() => {
    setMinecraftVersionsFailed(false);
    setFailedKey(null);
    setRound((now) => now + 1);
  }, []);

  const dismissFailure = useCallback(() => setFailure(null), []);

  const chosen = useMemo(
    () =>
      loader && loaderVersion ? { kind: loader, version: loaderVersion } : null,
    [loader, loaderVersion],
  );
  const ready =
    !creating && minecraftVersion !== null && (loader === null || !!chosen);

  const create = useCallback(() => {
    if (!ready || !minecraftVersion) return;
    setCreating(true);
    setFailure(null);
    createCustomInstance(name, minecraftVersion, chosen)
      .then((instance) => onCreated(instance))
      .catch((error: unknown) => {
        if (mounted.current) {
          setFailure(failureText(error, i18n._(CREATE_FAILURE)));
        }
      })
      .finally(() => {
        if (mounted.current) setCreating(false);
      });
  }, [ready, name, minecraftVersion, chosen, onCreated]);

  return {
    name,
    gameName: minecraftVersion ? customGameName(minecraftVersion, chosen) : "",
    minecraftVersion,
    minecraftVersions,
    minecraftVersionsFailed,
    loader,
    loaderVersion,
    loaderVersions,
    loaderVersionsFailed,
    ready,
    creating,
    failure,
    setName,
    setMinecraftVersion,
    setLoader,
    setLoaderVersion: setPickedLoaderVersion,
    retryVersions,
    create,
    dismissFailure,
  };
}
