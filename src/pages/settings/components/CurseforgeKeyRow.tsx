import { Button, cn, Input } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SettingText } from "@/components/ui/setting-rows";

const NAME = "CurseForge API key";
const HINT = "Asks CurseForge directly for content";
const REFUSED = "CurseForge refused this key";
const MASK = "••••••••••••••••";

interface CurseforgeKeyRowProps {
  form: SettingsForm;
}

export function CurseforgeKeyRow({
  form: { keyStatus, draft },
}: CurseforgeKeyRowProps) {
  const typed = draft.values?.curseforgeKey;
  const held = typed === null;
  const refusal =
    draft.refusal?.field === "curseforgeKey" ? draft.refusal.message : null;
  const problem = refusal ?? (held && keyStatus === "refused" ? REFUSED : null);
  const blocked = !draft.values || draft.saving;

  return (
    <div className="flex min-h-9 items-center justify-between gap-4">
      <div className="shrink-0">
        <SettingText name={NAME} hint={problem ?? HINT} problem={!!problem} />
      </div>
      <div className="flex min-w-0 items-center gap-2">
        <Input
          type="password"
          autoComplete="off"
          spellCheck={false}
          aria-label={NAME}
          aria-invalid={refusal !== null || undefined}
          placeholder="Paste your key"
          value={held ? MASK : (typed ?? "")}
          readOnly={held}
          disabled={blocked}
          onChange={(event) =>
            draft.change({ curseforgeKey: event.target.value })
          }
          className="w-72 min-w-0"
        />
        <Button
          variant="outline"
          tone="destructive"
          className={cn("w-20", !held && "invisible")}
          disabled={blocked || !held}
          aria-hidden={!held || undefined}
          onClick={() => draft.change({ curseforgeKey: "" })}
        >
          Remove
        </Button>
      </div>
    </div>
  );
}
