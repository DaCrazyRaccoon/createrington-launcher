import { useCallback, useRef, useState } from "react";
import { useLatest } from "@/hooks/use-latest";
import {
  contentKey,
  getRemovePlan,
  planContentFile,
  removeContent,
  switchContent,
  updateContent,
  updateDownloadOf,
  type ContentPlan,
  type ContentRow,
  type ContentUpdateRow,
  type RemovePlan,
} from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import { usePendingRows } from "@/pages/modpack/contents/hooks/use-pending-rows";

export interface Deletion {
  item: ContentRow;
  plan: RemovePlan;
  chosen: ReadonlySet<string>;
}

export type ChosenFile = Pick<
  ContentUpdateRow,
  "source" | "fileId" | "fileName"
> & { manual?: boolean };

export interface ContentActions {
  switched: ReadonlyMap<string, boolean>;
  updating: ReadonlyMap<string, true>;
  removing: ReadonlyMap<string, true>;
  failure: string | null;
  deletion: Deletion | null;
  manual: ContentPlan | null;
  track: <T>(operation: Promise<T>) => Promise<T>;
  reportFailure: (message: string) => void;
  switchOn: (item: ContentRow, enabled: boolean) => void;
  update: (item: ContentRow, update: ChosenFile) => void;
  askDelete: (item: ContentRow) => void;
  toggleChosen: (path: string) => void;
  cancelDelete: () => void;
  confirmDelete: () => void;
  closeManual: () => void;
  dismissFailure: () => void;
}

const UNKNOWN_FAILURE = "The change could not be made.";

export function useContentActions(
  instance: string,
  contents: Contents,
  onDownloadStart: () => void,
): ContentActions {
  const items = contents.items;
  const reloaded = !contents.failed && !contents.stale;
  const { shown: switched, start: startSwitch } = usePendingRows<boolean>(
    instance,
    items,
    true,
  );
  const { shown: updating, start: startUpdate } = usePendingRows<true>(
    instance,
    items,
    reloaded,
  );
  const { shown: removing, start: startRemoval } = usePendingRows<true>(
    instance,
    items,
    reloaded,
  );
  const [failure, setFailure] = useState<string | null>(null);
  const [deletion, setDeletion] = useState<Deletion | null>(null);
  const [manual, setManual] = useState<ContentPlan | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useLatest({ instance, contents, onDownloadStart });
  const plans = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setFailure(null);
    setDeletion(null);
    setManual(null);
  }

  const fail = useCallback((error: unknown) => {
    setFailure(isFailure(error) ? error.message : UNKNOWN_FAILURE);
  }, []);

  const track = useCallback(
    <T>(operation: Promise<T>): Promise<T> => {
      const of = instance;
      return operation.then((result) => {
        if (latest.current.instance === of) latest.current.contents.reload();
        return result;
      });
    },
    [instance, latest],
  );

  const switchOn = useCallback(
    (item: ContentRow, enabled: boolean) => {
      const of = instance;
      const key = contentKey(item.path, latest.current.contents.twins);
      const turn = startSwitch([key], enabled);
      setFailure(null);
      track(switchContent(instance, item.path, enabled))
        .then(() => {
          if (latest.current.instance === of) turn.settle();
        })
        .catch((error: unknown) => {
          if (latest.current.instance !== of) return;
          turn.drop();
          fail(error);
        });
    },
    [instance, latest, startSwitch, track, fail],
  );

  const update = useCallback(
    (item: ContentRow, update: ChosenFile) => {
      const of = instance;
      const isShown = () => latest.current.instance === of;
      const key = contentKey(item.path, latest.current.contents.twins);
      const turn = startUpdate([key], true);
      const plan = () => planContentFile(of, update.source, update.fileId);
      const explain = (planned: ContentPlan) => {
        turn.drop();
        setManual(planned);
      };
      const refuse = (cause: unknown) => {
        turn.drop();
        if (isFailure(cause) && cause.kind === "cancelled") return;
        fail(cause);
      };
      const download = () => {
        latest.current.onDownloadStart();
        track(
          updateContent(
            of,
            update.source,
            update.fileId,
            updateDownloadOf(item, update.fileName),
          ),
        )
          .then(() => {
            if (isShown()) turn.settle();
          })
          .catch((refusal: unknown) => {
            if (!isShown()) return;
            if (!isFailure(refusal) || refusal.kind !== "content-manual") {
              refuse(refusal);
              return;
            }
            plan().then(
              (planned) => {
                if (!isShown()) return;
                if (planned.file.download.url) refuse(refusal);
                else explain(planned);
              },
              () => {
                if (isShown()) refuse(refusal);
              },
            );
          });
      };
      setFailure(null);
      if (!update.manual) {
        download();
        return;
      }
      plan().then(
        (planned) => {
          if (!isShown()) return;
          if (planned.file.download.url) download();
          else explain(planned);
        },
        (error: unknown) => {
          if (isShown()) refuse(error);
        },
      );
    },
    [instance, latest, startUpdate, track, fail],
  );

  const closeManual = useCallback(() => {
    setManual(null);
    latest.current.contents.reload();
  }, [latest]);

  const askDelete = useCallback(
    (item: ContentRow) => {
      const of = instance;
      const request = ++plans.current;
      setFailure(null);
      getRemovePlan(instance, item.path)
        .then((plan) => {
          if (plans.current !== request || latest.current.instance !== of) {
            return;
          }
          setDeletion({ item, plan, chosen: new Set() });
        })
        .catch((error: unknown) => {
          if (plans.current !== request || latest.current.instance !== of) {
            return;
          }
          fail(error);
        });
    },
    [instance, latest, fail],
  );

  const toggleChosen = useCallback((path: string) => {
    setDeletion((now) => {
      if (!now) return now;
      const chosen = new Set(now.chosen);
      if (chosen.has(path)) chosen.delete(path);
      else chosen.add(path);
      return { ...now, chosen };
    });
  }, []);

  const cancelDelete = useCallback(() => {
    plans.current += 1;
    setDeletion(null);
  }, []);

  const confirmDelete = useCallback(() => {
    if (!deletion) return;
    const of = instance;
    const { twins } = latest.current.contents;
    const paths = [deletion.item.path, ...deletion.chosen];
    const turn = startRemoval(
      paths.map((path) => contentKey(path, twins)),
      true,
    );
    setDeletion(null);
    setFailure(null);
    track(removeContent(instance, paths))
      .then(() => {
        if (latest.current.instance === of) turn.settle();
      })
      .catch((error: unknown) => {
        if (latest.current.instance !== of) return;
        turn.drop();
        fail(error);
      });
  }, [instance, deletion, latest, startRemoval, track, fail]);

  const dismissFailure = useCallback(() => setFailure(null), []);
  const reportFailure = useCallback(
    (message: string) => setFailure(message),
    [],
  );

  return {
    switched,
    updating,
    removing,
    failure,
    deletion,
    manual,
    track,
    reportFailure,
    switchOn,
    update,
    askDelete,
    toggleChosen,
    cancelDelete,
    confirmDelete,
    closeManual,
    dismissFailure,
  };
}
