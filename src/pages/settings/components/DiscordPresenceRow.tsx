import { Switch } from "@createrington/ui";
import { useDiscordPresence } from "@/pages/settings/hooks/use-discord-presence";
import { SettingRow } from "@/components/ui/setting-rows";

const NAME = "Discord Rich Presence";
const HINT = "Shows what you play on Discord";

export function DiscordPresenceRow() {
  const presence = useDiscordPresence();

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
