import { useEffect, useState } from "react";
import type { Instance } from "../lib/instances";
import { modpackOf, withFallbackIcon, type Modpack } from "../lib/modpack";

export function useModpack(instance: Instance): Modpack {
  const modpack = modpackOf(instance);
  const { icon, fallbackIcon } = modpack;
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    if (icon === fallbackIcon) return;
    const probe = new Image();
    probe.onerror = () => setFailed(icon);
    probe.onload = () => setFailed((now) => (now === icon ? null : now));
    const ask = () => {
      probe.src = icon;
    };
    ask();
    window.addEventListener("online", ask);
    return () => {
      window.removeEventListener("online", ask);
      probe.onerror = null;
      probe.onload = null;
    };
  }, [icon, fallbackIcon]);

  return failed === icon ? withFallbackIcon(modpack) : modpack;
}
