import { useRef, useState } from "react";
import { isFailure, type Failure } from "../lib/failure";
import { shareGameLog } from "../lib/logs";
import { isWebLink } from "../lib/webLink";

export type LogShareState =
  | { status: "idle" }
  | { status: "sharing"; run: number }
  | { status: "shared"; url: string }
  | { status: "failed"; message: string };

export interface LogShare {
  state: LogShareState;
  share: () => void;
}

const IDLE: LogShareState = { status: "idle" };
const UNKNOWN_FAILURE = "The log could not be shared.";

export function useLogShare(instance: string, playing: boolean): LogShare {
  const [state, setState] = useState<LogShareState>(IDLE);
  const [wasPlaying, setWasPlaying] = useState(playing);
  const [shown, setShown] = useState(instance);
  const runs = useRef(0);

  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (playing) setState(IDLE);
  }
  if (instance !== shown) {
    setShown(instance);
    setState(IDLE);
  }

  function share() {
    if (state.status === "sharing") return;
    const run = ++runs.current;
    const settle = (result: LogShareState) =>
      setState((now) =>
        now.status === "sharing" && now.run === run ? result : now,
      );
    setState({ status: "sharing", run });
    shareGameLog(instance)
      .then((url) =>
        settle(
          isWebLink(url)
            ? { status: "shared", url }
            : { status: "failed", message: UNKNOWN_FAILURE },
        ),
      )
      .catch((error: unknown) => {
        const message = isFailure<Failure>(error)
          ? error.message
          : UNKNOWN_FAILURE;
        settle({ status: "failed", message });
      });
  }

  return { state, share };
}
