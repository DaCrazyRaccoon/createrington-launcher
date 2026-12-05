import { t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import { Check, Copy } from "lucide-react";
import { useCopied } from "@/hooks/use-copied";
import type { LogShareState } from "@/hooks/use-log-share";
import { openPage } from "@/components/open-page";
import { linkLabel } from "@/lib/web-link";

function SharedLink({ url }: { url: string }) {
  const { copied, flash } = useCopied();

  function handleCopy() {
    navigator.clipboard
      .writeText(url)
      .then(() => flash())
      .catch(() => undefined);
  }

  return (
    <div className="border-border flex items-center gap-2.5 rounded-lg border py-1.5 pr-2 pl-2.5">
      <button
        type="button"
        className="min-w-0 flex-1 cursor-pointer truncate text-left text-[13px] font-medium underline-offset-4 hover:underline"
        onClick={() => openPage(url)}
      >
        {linkLabel(url)}
      </button>
      <Button variant="outline" size="xs" className="mb-1" onClick={handleCopy}>
        {copied === null ? <Copy /> : <Check />}
        {copied === null ? t`Copy link` : t`Copied`}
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
