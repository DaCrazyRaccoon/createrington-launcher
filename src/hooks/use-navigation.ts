import { useCallback, useState } from "react";
import type { Page as ReportedPage } from "@/lib/generated/Page";
import {
  canGoBack,
  canGoForward,
  current,
  historyOf,
  visited,
  wentBack,
  wentForward,
} from "@/lib/history";

export type Page = Exclude<ReportedPage, "settings">;

export type ModpackSection = Exclude<Page, "downloads" | "servers" | "library">;

interface View {
  page: Page;
  library: boolean;
}

export interface Navigation {
  page: Page;
  inLibrary: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
  go: (page: Page) => void;
  back: () => void;
  forward: () => void;
}

const SECTIONS: Page[] = [
  "overview",
  "versions",
  "contents",
  "saves",
  "screenshots",
  "schematics",
  "options",
];

export function isSection(page: Page): page is ModpackSection {
  return SECTIONS.includes(page);
}

function viewOf(page: Page, from: View): View {
  if (page === "library") return { page, library: true };
  if (isSection(page)) return { page, library: false };
  return { page, library: from.library };
}

function isSameView(one: View, other: View): boolean {
  return one.page === other.page && one.library === other.library;
}

export function useNavigation(startInLibrary: boolean): Navigation {
  const [history, setHistory] = useState(() =>
    historyOf<View>(
      startInLibrary
        ? { page: "library", library: true }
        : { page: "overview", library: false },
    ),
  );
  const view = current(history);
  const go = useCallback((page: Page) => {
    setHistory((now) => visited(now, viewOf(page, current(now)), isSameView));
  }, []);

  return {
    page: view.page,
    inLibrary: view.library,
    canGoBack: canGoBack(history),
    canGoForward: canGoForward(history),
    go,
    back() {
      setHistory(wentBack);
    },
    forward() {
      setHistory(wentForward);
    },
  };
}
