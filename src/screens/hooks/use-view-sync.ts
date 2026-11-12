import { useEffect } from "react";
import type { Navigation } from "@/hooks/use-navigation";
import { onInstanceGone, type Instance } from "@/lib/instances";
import { setLastView } from "@/lib/library";
import { usePresencePage } from "@/screens/hooks/use-presence-page";

interface ViewSyncInput {
  instance: Instance;
  navigation: Navigation;
  pageHidden: boolean;
  settingsOpen: boolean;
}

export function useViewSync({
  instance,
  navigation,
  pageHidden,
  settingsOpen,
}: ViewSyncInput) {
  const id = instance.id;
  const inLibrary = navigation.inLibrary;
  const go = navigation.go;

  usePresencePage(
    instance,
    settingsOpen ? "settings" : navigation.page,
    inLibrary,
  );

  useEffect(() => {
    if (pageHidden) go(inLibrary ? "library" : "overview");
  }, [pageHidden, inLibrary, go]);

  useEffect(
    () =>
      onInstanceGone((gone) => {
        if (gone === id && !inLibrary) go("library");
      }),
    [id, inLibrary, go],
  );

  useEffect(() => {
    setLastView(
      inLibrary ? { kind: "library" } : { kind: "instance", id },
    ).catch(() => undefined);
  }, [inLibrary, id]);
}
