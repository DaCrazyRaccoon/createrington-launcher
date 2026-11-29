import { Button } from "@createrington/ui";
import { LogOut, UserPlus } from "lucide-react";
import { isSamePlayer, type Account, type Profile } from "@/lib/auth";
import { SETTINGS } from "@/lib/settingsSearch";
import { Blocked } from "@/components/ui/blocked";
import { ListRow } from "@/components/ui/list-row";
import { Pill } from "@/components/ui/pill";
import { PlayerHead } from "@/components/player-head";
import {
  SettingBlock,
  SettingText,
  SettingsSection,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.account;
const SWITCH_WAITS = "Wait for the downloads to finish";

interface AccountRowsProps {
  profile: Profile;
  accounts: Account[];
  downloading: boolean;
  adding: boolean;
  onSwitch: (account: string) => void;
  onAdd: () => void;
  onSignOut: (account: string) => void;
}

export function AccountRows({
  profile,
  accounts,
  downloading,
  adding,
  onSwitch,
  onAdd,
  onSignOut,
}: AccountRowsProps) {
  const listed = accounts.some((account) =>
    isSamePlayer(account.uuid, profile.uuid),
  )
    ? accounts
    : [profile, ...accounts];
  const handsOver = downloading && listed.length > 1;

  return (
    <SettingsSection>
      <SettingBlock setting={ROWS.accounts} className="flex flex-col gap-3">
        <SettingText setting={ROWS.accounts} />
        <ul className="border-border border-t">
          {listed.map((account) => {
            const active = isSamePlayer(account.uuid, profile.uuid);
            return (
              <ListRow
                key={account.uuid}
                as="li"
                className="grid-cols-[auto_minmax(0,1fr)_auto] gap-3 px-1"
              >
                <PlayerHead
                  skinUrl={account.skinUrl}
                  className="size-8 rounded-xs"
                />
                <div className="flex h-5 min-w-0 items-center gap-2">
                  <span className="truncate font-medium">{account.name}</span>
                  {active && <Pill tone="primary">Active</Pill>}
                </div>
                <div className="flex items-center gap-2">
                  {!active && (
                    <Blocked reason={downloading ? SWITCH_WAITS : null}>
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => onSwitch(account.uuid)}
                      >
                        Switch
                      </Button>
                    </Blocked>
                  )}
                  <Blocked reason={active && handsOver ? SWITCH_WAITS : null}>
                    <Button
                      variant="outline"
                      tone="destructive"
                      size="icon-sm"
                      aria-label={`Sign out ${account.name}`}
                      onClick={() => onSignOut(account.uuid)}
                    >
                      <LogOut />
                    </Button>
                  </Blocked>
                </div>
              </ListRow>
            );
          })}
        </ul>
        <Blocked reason={downloading ? SWITCH_WAITS : null}>
          <Button
            variant="outline"
            size="sm"
            className="self-start"
            aria-disabled={adding || undefined}
            onClick={() => {
              if (!adding) onAdd();
            }}
          >
            <UserPlus />
            Add an account
          </Button>
        </Blocked>
      </SettingBlock>
    </SettingsSection>
  );
}
