import { useCallback, useEffect, useState } from "react";
import type { WindowLink } from "../link";
import { rowsAfter, rowsWithOpen, type Row } from "./screen";

interface Screen {
  rows: Row[] | null;
  picked: string | null;
}

/** The launcher's screen as its probe tells it. `onReady` is called each time the launcher has started in the language. */
export function useScreen(
  link: WindowLink,
  language: string,
  onReady: () => void,
) {
  const [{ rows, picked }, setScreen] = useState<Screen>({
    rows: null,
    picked: null,
  });
  const setPicked = useCallback((id: string | null) => {
    setScreen((before) => ({
      rows: before.rows && rowsWithOpen(before.rows, id),
      picked: id,
    }));
  }, []);

  useEffect(() => {
    const stop = link.listen((message) => {
      if (message.type === "screen") {
        setScreen((before) => ({
          rows: rowsAfter(before.rows ?? [], message.texts, before.picked),
          picked: before.picked,
        }));
      } else if (message.type === "picked") {
        setPicked(message.id);
      } else if (message.language !== language) {
        link.send({ type: "language", code: language });
      } else {
        onReady();
      }
    });
    link.send({ type: "here" });
    link.send({ type: "language", code: language });
    const leave = () => link.send({ type: "bye" });
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      stop();
    };
  }, [link, language, onReady, setPicked]);

  return { rows, picked, setPicked };
}
