import { createElement } from "react";
import { toast } from "@createrington/ui";
import { FailureToast } from "../components/failure-toast";
import { FinishedToast, type ToastAction } from "../components/finished-toast";
import { backedUpText, backupProblemText, type BackupsMade } from "./backups";
import { isFailure } from "./failure";
import type { Finished } from "./mainAction";

const TOAST_MS = 6000;
const UNKNOWN_FAILURE = "Something went wrong inside the launcher.";

const TITLES: Record<Finished["purpose"], string> = {
  install: "Modpack installed",
  update: "Modpack updated",
  repair: "Game files repaired",
  remove: "Modpack removed",
  check: "Modpack checked",
};

type Card = () => ReturnType<typeof createElement>;

const live = new Map<string, Card>();
let count = 0;

function forget(id: string) {
  live.delete(id);
  toast.dismiss(id);
}

function show(id: string, card: Card) {
  live.set(id, card);
  toast.custom(card, {
    id,
    duration: document.hasFocus() ? TOAST_MS : Infinity,
    onDismiss: () => live.delete(id),
    onAutoClose: () => live.delete(id),
  });
}

export function showFailure(error: unknown): void {
  const id = `failure-${++count}`;
  const message = isFailure(error) ? error.message : UNKNOWN_FAILURE;
  show(id, () =>
    createElement(FailureToast, { message, onClose: () => forget(id) }),
  );
}

export function showFinished(
  finished: Finished,
  modpack: string,
  onPlay: () => void,
): void {
  const id = `finished-${++count}`;
  const title = TITLES[finished.purpose];
  const description = finished.version
    ? `${modpack} ${finished.version}`
    : modpack;
  const detail =
    finished.replaced.length > 0
      ? `Replaced custom content: ${finished.replaced.join(", ")}`
      : undefined;
  const playable =
    finished.purpose === "install" || finished.purpose === "update";
  const card: Card = () =>
    createElement(FinishedToast, {
      title,
      description,
      detail,
      action: playable
        ? {
            label: "Play",
            onClick: () => {
              forget(id);
              onPlay();
            },
          }
        : undefined,
      onClose: () => forget(id),
    });
  show(id, card);
}

export function showSaved(
  title: string,
  description: string,
  action?: ToastAction,
): void {
  const id = `saved-${++count}`;
  show(id, () =>
    createElement(FinishedToast, {
      title,
      description,
      action: action
        ? {
            label: action.label,
            onClick: () => {
              forget(id);
              action.onClick();
            },
          }
        : undefined,
      onClose: () => forget(id),
    }),
  );
}

export function showBackedUp(made: BackupsMade, modpack: string): void {
  const id = `backups-${++count}`;
  if (made.problem !== null) {
    const message = backupProblemText(made, modpack);
    show(id, () =>
      createElement(FailureToast, { message, onClose: () => forget(id) }),
    );
    return;
  }
  show(id, () =>
    createElement(FinishedToast, {
      title: "Worlds backed up",
      description: backedUpText(made, modpack),
      onClose: () => forget(id),
    }),
  );
}

export function showShortcutMade(name: string | null): void {
  if (name !== null) showSaved("Shortcut created", name);
}

export function holdToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: Infinity }));
}

export function releaseToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: TOAST_MS }));
}
