import { Button } from "@createrington/ui";
import { LogOut, UserPlus } from "lucide-react";
import { samePlayer, type Account, type Profile } from "@/lib/auth";
import { SETTINGS } from "@/lib/settingsSearch";
import { Hint } from "@/components/ui/hint";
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
    samePlayer(account.uuid, profile.uuid),
  )
    ? accounts
    : [profile, ...accounts];
  const handsOver = downloading && listed.length > 1;

  return (
    <SettingsSection title="Signed in">
      <SettingBlock setting={ROWS.accounts} className="flex flex-col gap-3">
        <SettingText setting={ROWS.accounts} />
        <ul className="border-border border-t">
          {listed.map((account) => {
            const active = samePlayer(account.uuid, profile.uuid);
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
                    <Hint
                      text={SWITCH_WAITS}
                      side="top"
                      when={() => downloading}
                    >
                      <Button
                        variant="outline"
                        size="sm"
                        aria-disabled={downloading}
                        className="aria-disabled:cursor-default aria-disabled:opacity-50"
                        onClick={() => {
                          if (!downloading) onSwitch(account.uuid);
                        }}
                      >
                        Switch
                      </Button>
                    </Hint>
                  )}
                  <Hint
                    text={SWITCH_WAITS}
                    side="top"
                    when={() => active && handsOver}
                  >
                    <Button
                      variant="outline"
                      tone="destructive"
                      size="sm"
                      aria-disabled={active && handsOver}
                      className="aria-disabled:cursor-default aria-disabled:opacity-50"
                      onClick={() => {
                        if (!(active && handsOver)) onSignOut(account.uuid);
                      }}
                    >
                      <LogOut />
                      Sign out
                    </Button>
                  </Hint>
                </div>
              </ListRow>
            );
          })}
        </ul>
        <Hint text={SWITCH_WAITS} side="top" when={() => downloading}>
          <Button
            variant="outline"
            size="sm"
            className="self-start aria-disabled:cursor-default aria-disabled:opacity-50"
            aria-disabled={downloading || adding}
            onClick={() => {
              if (!downloading && !adding) onAdd();
            }}
          >
            <UserPlus />
            Add an account
          </Button>
        </Hint>
      </SettingBlock>
    </SettingsSection>
  );
}
