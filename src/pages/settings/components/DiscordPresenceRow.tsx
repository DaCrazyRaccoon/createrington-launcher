import { Switch } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SettingRow } from "@/components/ui/setting-rows";

const NAME = "Discord Rich Presence";
const HINT = "Shows what you play on Discord";

interface DiscordPresenceRowProps {
  form: SettingsForm;
}

export function DiscordPresenceRow({
  form: { draft },
}: DiscordPresenceRowProps) {
  return (
    <SettingRow name={NAME} hint={HINT}>
      <Switch
        checked={draft.values?.discordPresence ?? false}
        disabled={!draft.values || draft.saving}
        className="disabled:cursor-default"
        aria-label={NAME}
        onCheckedChange={(on) => draft.change({ discordPresence: on })}
      />
    </SettingRow>
  );
}
