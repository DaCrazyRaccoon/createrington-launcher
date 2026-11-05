import { useEffect, useRef, useState } from "react";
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
  const decided = useRef(false);
  const [index, setIndex] = useState(0);

  useEffect(() => {
    getReleaseNotes()
      .then((loaded) => {
        setNotes(loaded.notes);
        setUnseen(loaded.unseen);
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (decided.current || !onScreen || !unseen || wanted === undefined) return;
    decided.current = true;
    const choice = wanted;
    markReleaseNotesSeen()
      .catch(() => undefined)
      .then(() => setOpen((shown) => shown ?? choice));
  }, [onScreen, unseen, wanted]);

  function show() {
    setIndex(0);
    setOpen(true);
  }

  return {
    notes,
    open: open ?? false,
    index,
    show,
    close: () => setOpen(false),
    goTo: setIndex,
  };
}
