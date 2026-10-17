import { useState } from "react";

export type LibraryView = "grid" | "list";

export interface LibraryViewState {
  view: LibraryView;
  setView: (view: LibraryView) => void;
}

const STORAGE_KEY = "library-view";

function stored(): LibraryView | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "grid" || value === "list" ? value : null;
  } catch {
    return null;
  }
}

function store(view: LibraryView) {
  try {
    localStorage.setItem(STORAGE_KEY, view);
  } catch {
    return;
  }
}

export function useLibraryView(): LibraryViewState {
  const [view, setView] = useState<LibraryView>(() => stored() ?? "grid");

  return {
    view,
    setView(next) {
      store(next);
      setView(next);
    },
  };
}
