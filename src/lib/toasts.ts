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
};

const held = new Map<string | number, () => void>();

export function windowInFront(): boolean {
  return document.hasFocus();
}

export function showFinished(
  finished: Finished,
  modpack: string,
  onPlay: () => void,
): void {
  const title = TITLES[finished.purpose];
  const description = finished.version
    ? `${modpack} ${finished.version}`
    : modpack;
  const playable =
    finished.purpose === "install" || finished.purpose === "update";
  const card = (id: string | number) =>
    createElement(FinishedToast, {
      title,
      description,
      onPlay: playable
        ? () => {
            toast.dismiss(id);
            onPlay();
          }
        : undefined,
      onClose: () => {
        held.delete(id);
        toast.dismiss(id);
      },
    });
  const inFront = windowInFront();
  const id = toast.custom(card, {
    duration: inFront ? TOAST_MS : Infinity,
    onDismiss: () => held.delete(id),
  });
  if (!inFront) {
    held.set(id, () => toast.custom(card, { id, duration: TOAST_MS }));
  }
}

export function releaseHeldToasts(): void {
  const release = [...held.values()];
  held.clear();
  release.forEach((start) => start());
}
