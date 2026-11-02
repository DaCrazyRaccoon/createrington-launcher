import { useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import type { GameFailureKind } from "@/lib/generated/GameFailureKind";
import {
  getOptions,
  saveOptions,
  type InstanceOptions,
  type OptionsChange,
} from "@/lib/settings";
import { showFailure } from "@/lib/toasts";
import { refusal, useDraft, type Draft, type Store } from "@/hooks/use-draft";

export type OptionsValues = {
  contentManagement: boolean;
  customMb: number | null;
  java: string | null;
  extraFlags: string;
  extraFlagsOn: boolean;
  environment: string;
  environmentOn: boolean;
};

export interface OptionsForm {
  stored: InstanceOptions | null;
  draft: Draft<OptionsValues>;
  turnFlagsOff: () => void;
}

export const JVM_DEFAULTS = {
  java: null,
  extraFlags: "",
  extraFlagsOn: true,
  environment: "",
  environmentOn: true,
} satisfies Partial<OptionsValues>;

const FIELDS: Partial<Record<GameFailureKind, keyof OptionsValues>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
};

export function isJvmDefault(values: OptionsValues): boolean {
  return (Object.keys(JVM_DEFAULTS) as (keyof typeof JVM_DEFAULTS)[]).every(
    (field) => values[field] === JVM_DEFAULTS[field],
  );
}

function valuesOf(stored: InstanceOptions): OptionsValues {
  const { java, extraFlags, extraFlagsOn, environment, environmentOn } =
    stored.jvm;
  return {
    contentManagement: stored.contentManagement,
    customMb: stored.memory.customMb,
    java: java.kind === "own" ? java.path : null,
    extraFlags,
    extraFlagsOn,
    environment,
    environmentOn,
  };
}

function changeOf(changes: Partial<OptionsValues>): OptionsChange {
  const { customMb, java } = changes;
  return {
    contentManagement: changes.contentManagement,
    memory:
      customMb === undefined
        ? undefined
        : customMb === null
          ? { kind: "launcher" }
          : { kind: "custom", memoryMb: customMb },
    java:
      java === undefined
        ? undefined
        : java === null
          ? { kind: "launcher" }
          : { kind: "own", path: java },
    extraFlags: changes.extraFlags,
    extraFlagsOn: changes.extraFlagsOn,
    environment: changes.environment,
    environmentOn: changes.environmentOn,
  };
}

function fieldOf(error: unknown): keyof OptionsValues | null {
  if (!isFailure<GameFailure>(error)) return null;
  return FIELDS[error.kind] ?? null;
}

export function useOptionsForm(
  instance: string,
  removals: number,
): OptionsForm {
  const [stored, setStored] = useState<InstanceOptions | null>(null);
  const [shown, setShown] = useState(instance);
  const request = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setStored(null);
  }

  useEffect(() => {
    const current = ++request.current;
    getOptions(instance)
      .then((loaded) => {
        if (current === request.current) setStored(loaded);
      })
      .catch(() => {
        if (current === request.current) setStored(null);
      });
  }, [instance, removals]);

  function save(change: OptionsChange): Promise<void> {
    const current = request.current;
    return saveOptions(instance, change).then((answer) => {
      if (current === request.current) setStored(answer);
    });
  }

  const store: Store<OptionsValues> = (changes) =>
    save(changeOf(changes)).catch((error: unknown) => {
      throw refusal<OptionsValues>(fieldOf(error), error);
    });

  return {
    stored,
    draft: useDraft(
      stored && valuesOf(stored),
      `${instance}:${removals}`,
      store,
    ),
    turnFlagsOff() {
      save({ extraFlagsOn: false }).catch(showFailure);
    },
  };
}
