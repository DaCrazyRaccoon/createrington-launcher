import { Button } from "@createrington/ui";
import { t } from "@lingui/core/macro";
import { LogOut, UserPlus } from "lucide-react";
import { isSamePlayer, type Account, type Profile } from "@/lib/auth";
import { SETTINGS } from "@/lib/settings-search";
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
  const switchWaits = t`Wait for the downloads to finish`;

  return (
    <SettingsSection>
      <SettingBlock setting={ROWS.accounts} className="flex flex-col gap-3">
        <SettingText setting={ROWS.accounts} />
        <ul className="border-border border-t">
          {listed.map((account) => {
            const active = isSamePlayer(account.uuid, profile.uuid);
            const name = account.name;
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
                  <span className="truncate font-medium">{name}</span>
                  {active && (
                    <Pill tone="primary">
                      {t({
                        message: "Active",
                        comment: "Marks the account that is signed in now",
                      })}
                    </Pill>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  {!active && (
                    <Blocked reason={downloading ? switchWaits : null}>
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => onSwitch(account.uuid)}
                      >
                        {t({
                          message: "Switch",
                          comment: "Button: makes this account the active one",
                        })}
                      </Button>
                    </Blocked>
                  )}
                  <Blocked reason={active && handsOver ? switchWaits : null}>
                    <Button
                      variant="outline"
                      tone="destructive"
                      size="icon-sm"
                      aria-label={t`Sign out ${name}`}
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
        <Blocked reason={downloading ? switchWaits : null}>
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
            {t`Add account`}
          </Button>
        </Blocked>
      </SettingBlock>
    </SettingsSection>
  );
}
