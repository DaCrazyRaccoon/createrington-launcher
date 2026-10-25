import { useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import {
  chooseJavaFile,
  getJvm,
  resetJvm,
  setJvmCollector,
  setJvmEnvironment,
  setJvmEnvironmentOn,
  setJvmFlags,
  setJvmFlagsOn,
  setJvmJava,
  type GarbageCollector,
  type JvmSettings,
} from "@/lib/jvm";
import { showFailure } from "@/lib/toasts";

export interface TypedField {
  text: string;
  problem: string | null;
  type: (text: string) => void;
  save: () => void;
  turn: (on: boolean) => void;
}

export interface Jvm {
  settings: JvmSettings | null;
  flags: TypedField;
  environment: TypedField;
  javaProblem: string | null;
  chooseJava: (path: string | null) => void;
  pickJava: () => void;
  chooseCollector: (collector: GarbageCollector) => void;
  reset: () => void;
}

interface Typed {
  flags: string;
  environment: string;
}

const UNTYPED: Typed = { flags: "", environment: "" };

export function useJvm(instance: string, removals: number): Jvm {
  const [settings, setSettings] = useState<JvmSettings | null>(null);
  const [typed, setTyped] = useState<Typed>(UNTYPED);
  const [flagsProblem, setFlagsProblem] = useState<string | null>(null);
  const [environmentProblem, setEnvironmentProblem] = useState<string | null>(
    null,
  );
  const [javaProblem, setJavaProblem] = useState<string | null>(null);
  const request = useRef(0);

  const sync = (answer: JvmSettings) => {
    setSettings(answer);
    setTyped({ flags: answer.extraFlags, environment: answer.environment });
    setFlagsProblem(null);
    setEnvironmentProblem(null);
    setJavaProblem(null);
  };

  useEffect(() => {
    const current = ++request.current;
    getJvm(instance)
      .then((loaded) => {
        if (current === request.current) sync(loaded);
      })
      .catch(() => {
        if (current === request.current) setSettings(null);
      });
  }, [instance, removals]);

  function store(save: () => Promise<JvmSettings>, syncTyped = false) {
    const current = ++request.current;
    const show = (answer: JvmSettings) => {
      if (current !== request.current) return;
      if (syncTyped) sync(answer);
      else setSettings(answer);
    };
    save()
      .then((answer) => {
        show(answer);
        setJavaProblem(null);
      })
      .catch((error: unknown) => {
        if (isFailure<GameFailure>(error) && error.kind === "flag") {
          setFlagsProblem(error.message);
        } else if (
          isFailure<GameFailure>(error) &&
          error.kind === "environment"
        ) {
          setEnvironmentProblem(error.message);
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
    flags: {
      text: typed.flags,
      problem: flagsProblem,
      type(text) {
        setTyped((now) => ({ ...now, flags: text }));
        setFlagsProblem(null);
      },
      save() {
        if (!settings || typed.flags.trim() === settings.extraFlags) return;
        store(() => setJvmFlags(instance, typed.flags), true);
      },
      turn(on) {
        store(() => setJvmFlagsOn(instance, on));
      },
    },
    environment: {
      text: typed.environment,
      problem: environmentProblem,
      type(text) {
        setTyped((now) => ({ ...now, environment: text }));
        setEnvironmentProblem(null);
      },
      save() {
        if (!settings || typed.environment.trim() === settings.environment) {
          return;
        }
        store(() => setJvmEnvironment(instance, typed.environment), true);
      },
      turn(on) {
        store(() => setJvmEnvironmentOn(instance, on));
      },
    },
    javaProblem,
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
    reset() {
      store(() => resetJvm(instance), true);
    },
  };
}
