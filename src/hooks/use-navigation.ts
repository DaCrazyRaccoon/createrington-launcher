import { useState } from "react";
import {
  canGoBack,
  canGoForward,
  current,
  startedAt,
  visited,
  wentBack,
  wentForward,
} from "../lib/history";

export type ModpackSection =
  "overview" | "versions" | "contents" | "screenshots" | "options";

export type Page = ModpackSection | "settings" | "downloads" | "servers";

export interface Navigation {
  page: Page;
  canGoBack: boolean;
  canGoForward: boolean;
  go: (page: Page) => void;
  back: () => void;
  forward: () => void;
}

const FIRST_PAGE: Page = "overview";

export function useNavigation(): Navigation {
  const [history, setHistory] = useState(() => startedAt(FIRST_PAGE));

  return {
    page: current(history),
    canGoBack: canGoBack(history),
    canGoForward: canGoForward(history),
    go(page) {
      setHistory((now) => visited(now, page));
    },
    back() {
      setHistory(wentBack);
    },
    forward() {
      setHistory(wentForward);
    },
  };
}
