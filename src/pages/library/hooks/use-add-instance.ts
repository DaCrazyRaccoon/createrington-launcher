import { useCallback, useEffect, useRef, useState } from "react";
import { projectKey, type ContentFile, type ContentSite } from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import { useLoaded } from "@/hooks/use-loaded";
import {
  useSiteSearch,
  type Narrowable,
  type SiteSearch,
} from "@/hooks/use-site-search";
import type { InstallFailure } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import {
  addPackVersion,
  getMinecraftVersions,
  newestPack,
  searchOfPacks,
  type PackHit,
  type PackHits,
} from "@/lib/modpacks";

export type PackSite = ContentSite | "createrington";

export interface AddInstance
  extends
    Omit<SiteSearch<PackHits>, "setKind" | "setSite" | "refresh">,
    Narrowable {
  packSite: PackSite;
  installFailure: Failed | null;
  installing: string | null;
  setPackSite: (site: PackSite) => void;
  install: (hit: PackHit) => void;
  installFile: (hit: PackHit, file: ContentFile) => void;
}

export interface Failed {
  key: string;
  message: string;
}

const ADD_FAILURE = "The modpack could not be added.";

function searchedSiteOf(packSite: PackSite): ContentSite {
  return packSite === "createrington" ? "modrinth" : packSite;
}

function wasCancelled(error: unknown): boolean {
  return isFailure<InstallFailure>(error) && error.kind === "cancelled";
}

export function useAddInstance(
  onCreated: (instance: Instance) => Promise<void>,
  firstSite: PackSite,
  blockedSite: ContentSite | null,
): AddInstance {
  const [packSite, setPackSiteState] = useState<PackSite>(firstSite);
  const [installFailure, setInstallFailure] = useState<Failed | null>(null);
  const [installing, setInstalling] = useState<string | null>(null);
  const minecraftVersions = useLoaded(getMinecraftVersions).value;
  const mounted = useRef(true);
  const search = useSiteSearch(searchOfPacks, {
    firstSite: searchedSiteOf(firstSite),
    firstKind: "modpack",
    blockedSite,
    paused: packSite === "createrington",
  });
  const {
    site,
    narrowing,
    setSite,
    dismissFailure: dismissSearchFailure,
  } = search;

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const setPackSite = useCallback(
    (next: PackSite) => {
      setPackSiteState(next);
      setSite(searchedSiteOf(next));
    },
    [setSite],
  );

  const dismissFailure = useCallback(() => {
    setInstallFailure(null);
    dismissSearchFailure();
  }, [dismissSearchFailure]);

  const add = useCallback(
    (key: string, versionId: Promise<string>) => {
      setInstalling(key);
      setInstallFailure(null);
      versionId
        .then((id) => addPackVersion(site, id))
        .then((instance) => onCreated(instance))
        .catch((error: unknown) => {
          if (mounted.current && !wasCancelled(error)) {
            setInstallFailure({
              key,
              message: isFailure(error) ? error.message : ADD_FAILURE,
            });
          }
        })
        .finally(() => {
          if (mounted.current) setInstalling(null);
        });
    },
    [site, onCreated],
  );

  const install = useCallback(
    (hit: PackHit) => {
      const newest = newestPack(
        site,
        hit.id,
        narrowing.loader,
        narrowing.minecraftVersion,
      ).then((file) => file.id);
      add(projectKey(hit), newest);
    },
    [site, narrowing, add],
  );

  const installFile = useCallback(
    (hit: PackHit, file: ContentFile) => {
      add(projectKey(hit), Promise.resolve(file.id));
    },
    [add],
  );

  return {
    ...search,
    packSite,
    target: null,
    minecraftVersions,
    installFailure,
    installing,
    setPackSite,
    dismissFailure,
    install,
    installFile,
  };
}
