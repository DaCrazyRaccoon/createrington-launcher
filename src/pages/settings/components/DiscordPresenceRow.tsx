import { Switch } from "@createrington/ui";
import type { DiscordPresence } from "@/pages/settings/hooks/use-discord-presence";
import { SettingRow } from "@/components/ui/setting-rows";

const NAME = "Discord Rich Presence";
const HINT = "Shows what you play on Discord";

interface DiscordPresenceRowProps {
  presence: DiscordPresence;
}

export function DiscordPresenceRow({ presence }: DiscordPresenceRowProps) {
  return (
    <SettingRow name={NAME} hint={HINT}>
      <Switch
        checked={presence.on ?? false}
        disabled={presence.on === null}
        className="disabled:cursor-default"
        aria-label={NAME}
        onCheckedChange={presence.turn}
      />
    </SettingRow>
  );
}
