import { t } from "@lingui/core/macro";
import { useRef, useState } from "react";
import { failureText } from "@/lib/failure";
import { isWebLink } from "@/lib/web-link";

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
            : { status: "failed", message: t`Could not share the log.` },
        ),
      )
      .catch((error: unknown) => {
        settle({
          status: "failed",
          message: failureText(error, t`Could not share the log.`),
        });
      });
  }

  return { state, share, reset: () => setState(IDLE) };
}
