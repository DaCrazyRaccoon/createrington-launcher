import { Button, Input } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SETTINGS } from "@/lib/settingsSearch";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

const SETTING = SETTINGS.integrations.curseforgeKey;
const LABEL = "CurseForge API key";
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

  return (
    <SettingBlock
      setting={SETTING}
      className="flex min-h-9 items-center justify-between gap-4"
    >
      <div className="shrink-0">
        <SettingText
          setting={SETTING}
          hint={problem ?? undefined}
          problem={!!problem}
        />
      </div>
      <div className="flex min-w-0 items-center gap-2">
        <Input
          type="password"
          autoComplete="off"
          spellCheck={false}
          aria-label={LABEL}
          aria-invalid={refusal !== null || undefined}
          placeholder="Paste your key"
          value={held ? MASK : (typed ?? "")}
          readOnly={held}
          disabled={!draft.values}
          onChange={(event) =>
            draft.change({ curseforgeKey: event.target.value })
          }
          className="w-72 min-w-0"
        />
        {held && (
          <Button
            variant="outline"
            tone="destructive"
            className="w-20"
            onClick={() => draft.change({ curseforgeKey: "" })}
          >
            Remove
          </Button>
        )}
      </div>
    </SettingBlock>
  );
}
