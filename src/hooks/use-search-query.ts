import { useCallback, useEffect, useState } from "react";
import { searchQueryOf } from "@/lib/contents";

const TYPING_PAUSE_MS = 500;

export interface SearchQuery {
  query: string;
  submit: () => void;
}

export function useSearchQuery(text: string): SearchQuery {
  const [query, setQuery] = useState("");

  useEffect(() => {
    const timer = setTimeout(
      () => setQuery(searchQueryOf(text)),
      TYPING_PAUSE_MS,
    );
    return () => clearTimeout(timer);
  }, [text]);

  const submit = useCallback(() => setQuery(text.trim()), [text]);

  return { query, submit };
}
