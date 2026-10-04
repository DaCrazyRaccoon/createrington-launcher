import { useEffect, useState } from "react";
import {
  getReleaseNotes,
  markReleaseNotesSeen,
  type ReleaseNote,
} from "../lib/notes";

export interface ReleaseNotesView {
  notes: ReleaseNote[];
  open: boolean;
  index: number;
  show: () => void;
  close: () => void;
  goTo: (index: number) => void;
}

export function useReleaseNotes(): ReleaseNotesView {
  const [notes, setNotes] = useState<ReleaseNote[]>([]);
  const [open, setOpen] = useState(false);
  const [index, setIndex] = useState(0);

  useEffect(() => {
    getReleaseNotes()
      .then((loaded) => {
        setNotes(loaded.notes);
        if (!loaded.unseen) return;
        setOpen(true);
        markReleaseNotesSeen().catch(() => undefined);
      })
      .catch(() => undefined);
  }, []);

  function show() {
    setIndex(0);
    setOpen(true);
  }

  return {
    notes,
    open,
    index,
    show,
    close: () => setOpen(false),
    goTo: setIndex,
  };
}
