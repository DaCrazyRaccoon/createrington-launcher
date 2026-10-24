import { useCallback, useEffect, useRef, useState } from "react";
import { searchQueryOf } from "@/lib/contents";

const TYPING_PAUSE_MS = 500;

export interface SearchQuery {
  query: string;
  submit: () => void;
}

export function useSearchQuery(text: string): SearchQuery {
  const [query, setQuery] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    timer.current = setTimeout(
      () => setQuery(searchQueryOf(text)),
      TYPING_PAUSE_MS,
    );
    return () => clearTimeout(timer.current);
  }, [text]);

  const submit = useCallback(() => {
    clearTimeout(timer.current);
    setQuery(text.trim());
  }, [text]);

  return { query, submit };
}
