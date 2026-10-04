import { useEffect, useRef, useState } from "react";
import { Button } from "@createrington/ui";
import { Check, Copy } from "lucide-react";
import type { LogShareState } from "../hooks/use-log-share";
import { openLink } from "../lib/links";
import { linkLabel } from "../lib/webLink";

const COPIED_FOR_MS = 2000;

function SharedLink({ url }: { url: string }) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => () => clearTimeout(timer.current), []);

  function handleCopy() {
    navigator.clipboard
      .writeText(url)
      .then(() => {
        setCopied(true);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(false), COPIED_FOR_MS);
      })
      .catch(() => undefined);
  }

  return (
    <div className="border-border flex items-center gap-2.5 rounded-lg border py-1.5 pr-2 pl-2.5">
      <button
        type="button"
        className="min-w-0 flex-1 cursor-pointer truncate text-left text-[13px] font-medium underline-offset-4 hover:underline"
        onClick={() => openLink(url).catch(() => undefined)}
      >
        {linkLabel(url)}
      </button>
      <Button variant="outline" size="xs" className="mb-1" onClick={handleCopy}>
        {copied ? <Check /> : <Copy />}
        {copied ? "Copied" : "Copy link"}
      </Button>
    </div>
  );
}

export function LogShareResult({ state }: { state: LogShareState }) {
  if (state.status === "failed") {
    return <p className="text-destructive text-[13px]">{state.message}</p>;
  }
  if (state.status !== "shared") return null;
  return <SharedLink key={state.url} url={state.url} />;
}
