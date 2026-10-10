import { createElement } from "react";
import { toast } from "@createrington/ui";
import { FinishedToast } from "../components/finished-toast";
import type { Finished } from "./mainAction";

const TOAST_MS = 6000;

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
      onPlay: playable
        ? () => {
            forget(id);
            onPlay();
          }
        : undefined,
      onClose: () => forget(id),
    });
  live.set(id, card);
  toast.custom(card, {
    id,
    duration: document.hasFocus() ? TOAST_MS : Infinity,
    onDismiss: () => live.delete(id),
    onAutoClose: () => live.delete(id),
  });
}

export function holdToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: Infinity }));
}

export function releaseToasts(): void {
  live.forEach((card, id) => toast.custom(card, { id, duration: TOAST_MS }));
}
