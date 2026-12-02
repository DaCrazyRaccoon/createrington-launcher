import { Button, Input } from "@createrington/ui";
import { Trash2 } from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { problemOf } from "@/lib/draft";
import { SETTINGS } from "@/lib/settings-search";
import { SettingBlock, SettingText } from "@/components/ui/setting-rows";

const SETTING = SETTINGS.integrations.curseforgeKey;
const MASK = "••••••••••••••••";

export function CurseforgeKeyRow() {
  const { keyStatus, draft } = useSettings().form;
  const typed = draft.values?.curseforgeKey;
  const held = typed === null;
  const refusal = problemOf(draft.refusal, "curseforgeKey");
  const problem =
    refusal ??
    (held && keyStatus === "refused" ? t`CurseForge refused this key` : null);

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
          aria-label={i18n._(SETTING.name)}
          aria-invalid={refusal !== null || undefined}
          placeholder={t`Paste your key`}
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
            size="icon"
            aria-label={t`Remove the CurseForge API key`}
            onClick={() => draft.change({ curseforgeKey: "" })}
          >
            <Trash2 />
          </Button>
        )}
      </div>
    </SettingBlock>
  );
}
