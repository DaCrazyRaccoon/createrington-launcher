import { useEffect, useState } from "react";
import {
  getReleaseNotes,
  markReleaseNotesSeen,
  type ReleaseNote,
} from "@/lib/notes";

export interface ReleaseNotesView {
  notes: ReleaseNote[];
  open: boolean;
  index: number;
  show: () => void;
  close: () => void;
  goTo: (index: number) => void;
}

export function useReleaseNotes(
  onScreen: boolean,
  wanted: boolean | undefined,
): ReleaseNotesView {
  const [notes, setNotes] = useState<ReleaseNote[]>([]);
  const [unseen, setUnseen] = useState(false);
  const [open, setOpen] = useState<boolean | null>(null);
  const [index, setIndex] = useState(0);
  const shownAfterUpdate = onScreen && unseen;

  useEffect(() => {
    getReleaseNotes()
      .then((loaded) => {
        setNotes(loaded.notes);
        setUnseen(loaded.unseen);
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (shownAfterUpdate) markReleaseNotesSeen().catch(() => undefined);
  }, [shownAfterUpdate]);

  function show() {
    setIndex(0);
    setOpen(true);
  }

  return {
    notes,
    open: open ?? (unseen && wanted === true),
    index,
    show,
    close: () => setOpen(false),
    goTo: setIndex,
  };
}
