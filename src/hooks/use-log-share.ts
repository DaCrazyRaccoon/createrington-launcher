import { useRef, useState } from "react";
import { isFailure, type Failure } from "../lib/failure";
import { shareGameLog } from "../lib/logs";
import { isWebLink } from "../lib/webLink";

export type LogShareState =
  | { status: "idle" }
  | { status: "sharing" }
  | { status: "shared"; url: string }
  | { status: "failed"; message: string };

export interface LogShare {
  state: LogShareState;
  share: () => void;
}

const IDLE: LogShareState = { status: "idle" };
const UNKNOWN_FAILURE = "The log could not be shared.";

export function useLogShare(playing: boolean): LogShare {
  const [state, setState] = useState<LogShareState>(IDLE);
  const [wasPlaying, setWasPlaying] = useState(playing);
  const run = useRef(0);

  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (playing) setState(IDLE);
  }

  function share() {
    const started = ++run.current;
    setState({ status: "sharing" });
    shareGameLog()
      .then((url) => {
        if (started !== run.current) return;
        setState(
          isWebLink(url)
            ? { status: "shared", url }
            : { status: "failed", message: UNKNOWN_FAILURE },
        );
      })
      .catch((error: unknown) => {
        if (started !== run.current) return;
        const message = isFailure<Failure>(error)
          ? error.message
          : UNKNOWN_FAILURE;
        setState({ status: "failed", message });
      });
  }

  return { state, share };
}
