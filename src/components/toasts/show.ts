import { createElement } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { listLabel } from "@/lib/format";
import { toast } from "@createrington/ui";
import { announce } from "@/lib/announce";
import { FailureToast } from "@/components/toasts/failure-toast";
import {
  FinishedToast,
  type ToastAction,
} from "@/components/toasts/finished-toast";
import {
  backedUpText,
  backupProblemText,
  type BackupsMade,
} from "@/lib/backups";
import { failureText } from "@/lib/failure";
import type { Finished } from "@/lib/main-action";
import { noticeOnDesktop, wantsNotice } from "@/lib/notices";

const TOAST_MS = 6000;
const UNKNOWN_FAILURE = msg`Something went wrong.`;

const NOTICED: Finished["purpose"][] = ["install", "update", "repair"];

export interface UpdateNotice {
  key: string;
  title: string;
  description: string;
  sentence: string;
  action?: ToastAction;
}

const TITLES: Record<Finished["purpose"], MessageDescriptor> = {
  install: msg`Modpack installed`,
  update: msg`Modpack updated`,
  repair: msg`Game files repaired`,
  remove: msg`Instance removed`,
  check: msg`Instance checked`,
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

export function showFailure(error: unknown, action?: ToastAction): void {
  const id = `failure-${++count}`;
  const message =
    typeof error === "string"
      ? error
      : failureText(error, i18n._(UNKNOWN_FAILURE));
  show(id, () =>
    createElement(FailureToast, {
      message,
      action: closing(id, action),
      onClose: () => forget(id),
    }),
  );
}

export function showFinished(
  finished: Finished,
  modpack: string,
  onPlay: () => void,
): void {
  if (NOTICED.includes(finished.purpose) && !wantsNotice("finished")) {
    announce(i18n._(TITLES[finished.purpose]));
    return;
  }
  const id = `finished-${++count}`;
  const title = i18n._(TITLES[finished.purpose]);
  const description = finished.version
    ? `${modpack} ${finished.version}`
    : modpack;
  const files = listLabel(finished.replaced);
  const detail =
    finished.replaced.length > 0
      ? t`Replaced custom content: ${files}`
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
            label: t({
              message: "Play",
              comment: "Button in a toast: starts the game",
            }),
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

function closing(id: string, action?: ToastAction): ToastAction | undefined {
  return action
    ? {
        label: action.label,
        onClick: () => {
          forget(id);
          action.onClick();
        },
      }
    : undefined;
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
      action: closing(id, action),
      onClose: () => forget(id),
    }),
  );
}

const announced = new Set<string>();

export function showUpdate(update: UpdateNotice): void {
  if (announced.has(update.key) || !wantsNotice("update")) return;
  announced.add(update.key);
  const id = `update-${++count}`;
  show(id, () =>
    createElement(FinishedToast, {
      title: update.title,
      description: update.description,
      tone: "update",
      action: closing(id, update.action),
      onClose: () => forget(id),
    }),
  );
  noticeOnDesktop("update", update.sentence).catch(() => undefined);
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
      title: t`Worlds backed up`,
      description: backedUpText(made, modpack),
      onClose: () => forget(id),
    }),
  );
}

export function showShortcutMade(name: string | null): void {
  if (name !== null) showSaved(t`Shortcut created`, name);
}

export function holdToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: Infinity }));
}

export function releaseToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: TOAST_MS }));
}
