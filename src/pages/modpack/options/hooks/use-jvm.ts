import { useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import {
  chooseJavaFile,
  getJvm,
  resetJvm,
  setJvmCollector,
  setJvmFlags,
  setJvmJava,
  setJvmPreset,
  type FlagPreset,
  type GarbageCollector,
  type JvmSettings,
} from "@/lib/jvm";
import { showFailure } from "@/lib/toasts";

export interface Jvm {
  settings: JvmSettings | null;
  flags: string;
  flagsProblem: string | null;
  javaProblem: string | null;
  typeFlags: (text: string) => void;
  saveFlags: () => void;
  chooseJava: (path: string | null) => void;
  pickJava: () => void;
  chooseCollector: (collector: GarbageCollector) => void;
  choosePreset: (preset: FlagPreset | null) => void;
  reset: () => void;
}

export function useJvm(instance: string, removals: number): Jvm {
  const [settings, setSettings] = useState<JvmSettings | null>(null);
  const [flags, setFlags] = useState("");
  const [flagsProblem, setFlagsProblem] = useState<string | null>(null);
  const [javaProblem, setJavaProblem] = useState<string | null>(null);
  const request = useRef(0);

  useEffect(() => {
    const current = ++request.current;
    getJvm(instance)
      .then((loaded) => {
        if (current !== request.current) return;
        setSettings(loaded);
        setFlags(loaded.extraFlags);
        setFlagsProblem(null);
        setJavaProblem(null);
      })
      .catch(() => {
        if (current === request.current) setSettings(null);
      });
  }, [instance, removals]);

  function store(save: () => Promise<JvmSettings>, syncFlags = false) {
    const current = ++request.current;
    const show = (answer: JvmSettings) => {
      if (current !== request.current) return;
      setSettings(answer);
      if (syncFlags) setFlags(answer.extraFlags);
    };
    save()
      .then((answer) => {
        show(answer);
        setJavaProblem(null);
        if (syncFlags) setFlagsProblem(null);
      })
      .catch((error: unknown) => {
        if (isFailure<GameFailure>(error) && error.kind === "flag") {
          setFlagsProblem(error.message);
        } else if (isFailure<GameFailure>(error) && error.kind === "java") {
          setJavaProblem(error.message);
        } else {
          showFailure(error);
        }
        getJvm(instance)
          .then(show)
          .catch(() => undefined);
      });
  }

  return {
    settings,
    flags,
    flagsProblem,
    javaProblem,
    typeFlags(text) {
      setFlags(text);
      setFlagsProblem(null);
    },
    saveFlags() {
      if (!settings || flags.trim() === settings.extraFlags) return;
      store(() => setJvmFlags(instance, flags), true);
    },
    chooseJava(path) {
      store(() => setJvmJava(instance, path));
    },
    pickJava() {
      chooseJavaFile()
        .then((path) => {
          if (path) store(() => setJvmJava(instance, path));
        })
        .catch(showFailure);
    },
    chooseCollector(collector) {
      if (settings?.collector === collector) return;
      store(() => setJvmCollector(instance, collector));
    },
    choosePreset(preset) {
      if (settings?.preset === preset) return;
      store(() => setJvmPreset(instance, preset));
    },
    reset() {
      store(() => resetJvm(instance), true);
    },
  };
}
