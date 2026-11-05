import { useRef, useState } from "react";
import { isFailure, type Failure } from "@/lib/failure";
import { isWebLink } from "@/lib/webLink";

export type ShareState =
  | { status: "idle" }
  | { status: "sharing"; run: number }
  | { status: "shared"; url: string }
  | { status: "failed"; message: string };

export interface Share {
  state: ShareState;
  share: () => void;
  reset: () => void;
}

const IDLE: ShareState = { status: "idle" };
const UNKNOWN_FAILURE = "The log could not be shared.";

export function useShare(request: () => Promise<string>): Share {
  const [state, setState] = useState<ShareState>(IDLE);
  const runs = useRef(0);

  function share() {
    if (state.status === "sharing") return;
    const run = ++runs.current;
    const settle = (result: ShareState) =>
      setState((now) =>
        now.status === "sharing" && now.run === run ? result : now,
      );
    setState({ status: "sharing", run });
    request()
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

  return { state, share, reset: () => setState(IDLE) };
}
