import { useEffect } from "react";
import type { Navigation } from "@/hooks/use-navigation";
import { onInstanceGone } from "@/lib/instances";
import { setLastView } from "@/lib/library";

interface ViewSyncInput {
  instance: string;
  navigation: Navigation;
  pageHidden: boolean;
}

export function useViewSync({
  instance,
  navigation,
  pageHidden,
}: ViewSyncInput) {
  const inLibrary = navigation.inLibrary;
  const go = navigation.go;

  useEffect(() => {
    if (pageHidden) go(inLibrary ? "library" : "overview");
  }, [pageHidden, inLibrary, go]);

  useEffect(
    () =>
      onInstanceGone((gone) => {
        if (gone === instance && !inLibrary) go("library");
      }),
    [instance, inLibrary, go],
  );

  useEffect(() => {
    setLastView(
      inLibrary ? { kind: "library" } : { kind: "instance", id: instance },
    ).catch(() => undefined);
  }, [inLibrary, instance]);
}
