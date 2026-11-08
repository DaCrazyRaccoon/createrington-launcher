import { useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";

export type DraftValues = Record<string, string | number | boolean | null>;

export interface Refusal<T extends DraftValues> {
  field: keyof T | null;
  message: string;
}

export type Store<T extends DraftValues> = (
  changes: Partial<T>,
  settled: (fields: (keyof T)[]) => void,
) => Promise<void>;

export interface Draft<T extends DraftValues> {
  values: T | null;
  changed: boolean;
  saving: boolean;
  refusal: Refusal<T> | null;
  flashes: number;
  change: (patch: Partial<T>) => void;
  revert: () => void;
  save: () => void;
  holds: () => boolean;
}

const NOT_SAVED = "The settings could not be saved.";

export function refusal<T extends DraftValues>(
  field: keyof T | null,
  error: unknown,
): Refusal<T> {
  return { field, message: isFailure(error) ? error.message : NOT_SAVED };
}

function isRefusal<T extends DraftValues>(error: unknown): error is Refusal<T> {
  return (
    typeof error === "object" &&
    error !== null &&
    "field" in error &&
    "message" in error
  );
}

function changesOf<T extends DraftValues>(
  stored: T,
  pending: Partial<T>,
): Partial<T> {
  const changes: Partial<T> = {};
  for (const field of Object.keys(pending) as (keyof T)[]) {
    if (!Object.is(pending[field], stored[field])) {
      changes[field] = pending[field];
    }
  }
  return changes;
}

function withoutSaved<T extends DraftValues>(
  pending: Partial<T>,
  saved: Partial<T>,
  fields: (keyof T)[],
): Partial<T> {
  const left = { ...pending };
  for (const field of fields) {
    if (Object.is(left[field], saved[field])) delete left[field];
  }
  return left;
}

export function useDraft<T extends DraftValues>(
  stored: T | null,
  scope: string,
  store: Store<T>,
): Draft<T> {
  const [drafts, setDrafts] = useState<Record<string, Partial<T>>>({});
  const [refused, setRefused] = useState<Refusal<T> | null>(null);
  const [saving, setSaving] = useState(false);
  const [flashes, setFlashes] = useState(0);
  const [shownScope, setShownScope] = useState(scope);
  const request = useRef(0);

  if (scope !== shownScope) {
    setShownScope(scope);
    setRefused(null);
    setSaving(false);
  }

  useEffect(() => {
    request.current += 1;
  }, [scope]);

  const pending = drafts[scope] ?? {};
  const changes = stored ? changesOf(stored, pending) : {};
  const changed = Object.keys(changes).length > 0;

  function update(of: string, next: (now: Partial<T>) => Partial<T>) {
    setDrafts((all) => ({ ...all, [of]: next(all[of] ?? {}) }));
  }

  return {
    values: stored && { ...stored, ...pending },
    changed,
    saving,
    refusal: refused,
    flashes,
    change(patch) {
      update(scope, (now) => {
        const next = { ...now };
        for (const field of Object.keys(patch) as (keyof T)[]) {
          if (patch[field] === undefined) delete next[field];
          else next[field] = patch[field];
        }
        return next;
      });
      if (refused && (refused.field === null || refused.field in patch)) {
        setRefused(null);
      }
    },
    revert() {
      if (saving) return;
      update(scope, () => ({}));
      setRefused(null);
    },
    save() {
      if (saving || !changed) return;
      const current = ++request.current;
      const live = () => current === request.current;
      const of = scope;
      const settle = (fields: (keyof T)[]) => {
        update(of, (now) => withoutSaved(now, changes, fields));
      };
      setSaving(true);
      setRefused(null);
      store(changes, settle)
        .then(() => settle(Object.keys(changes) as (keyof T)[]))
        .catch((error: unknown) => {
          if (live()) {
            setRefused(isRefusal<T>(error) ? error : refusal(null, error));
          }
        })
        .finally(() => {
          if (live()) setSaving(false);
        });
    },
    holds() {
      if (!changed && !saving) return false;
      setFlashes((count) => count + 1);
      return true;
    },
  };
}
