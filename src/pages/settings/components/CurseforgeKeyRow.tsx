import { useState, type FormEvent } from "react";
import { Button, Input } from "@createrington/ui";
import { LoaderCircle } from "lucide-react";
import type { CurseforgeKey } from "@/pages/settings/hooks/use-curseforge-key";
import { SettingText } from "@/components/ui/setting-rows";

const NAME = "CurseForge API key";
const HINT = "Asks CurseForge directly for content";
const REFUSED = "CurseForge refused this key";
const MASK = "••••••••••••••••";

interface CurseforgeKeyRowProps {
  curseforgeKey: CurseforgeKey;
}

export function CurseforgeKeyRow({
  curseforgeKey: key,
}: CurseforgeKeyRowProps) {
  const [draft, setDraft] = useState("");
  const loading = key.status === null;
  const held = key.status === "set" || key.status === "refused";
  const problem = key.failure ?? (key.status === "refused" ? REFUSED : null);
  const blocked = loading || key.busy;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = draft.trim();
    if (held || blocked || !value) return;
    key.save(value).then((saved) => {
      if (saved) setDraft("");
    });
  }

  return (
    <form
      onSubmit={submit}
      className="flex min-h-9 items-center justify-between gap-4"
    >
      <div className="shrink-0">
        <SettingText name={NAME} hint={problem ?? HINT} problem={!!problem} />
      </div>
      <div className="flex min-w-0 items-center gap-2">
        <Input
          type="password"
          autoComplete="off"
          spellCheck={false}
          aria-label={NAME}
          placeholder="Paste your key"
          value={held ? MASK : draft}
          readOnly={held}
          disabled={blocked}
          onChange={(event) => setDraft(event.target.value)}
          className="w-72 min-w-0"
        />
        {held ? (
          <Button
            type="button"
            variant="outline"
            tone="destructive"
            className="w-20"
            disabled={blocked}
            onClick={() => key.remove()}
          >
            {key.busy ? <LoaderCircle className="animate-spin" /> : "Remove"}
          </Button>
        ) : (
          <Button
            type="submit"
            variant="outline"
            className="w-20"
            disabled={blocked || !draft.trim()}
          >
            {key.busy ? <LoaderCircle className="animate-spin" /> : "Save"}
          </Button>
        )}
      </div>
    </form>
  );
}
