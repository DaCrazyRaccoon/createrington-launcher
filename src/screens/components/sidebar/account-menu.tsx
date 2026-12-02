import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@createrington/ui";
import { ChevronsUpDown, LogOut } from "lucide-react";
import { isSamePlayer, type Account, type Profile } from "@/lib/auth";
import { Blocked } from "@/components/ui/blocked";
import { PlayerHead } from "@/components/player-head";
import { SidebarItem } from "@/screens/components/sidebar/sidebar-item";

const SWITCH_WAITS = msg`Wait for the downloads to finish`;

interface AccountMenuProps {
  collapsed: boolean;
  profile: Profile;
  accounts: Account[];
  downloading: boolean;
  version: string | null;
  onSwitch: (account: string) => void;
  onSignOut: () => void;
  onReleaseNotes?: () => void;
}

export function AccountMenu({
  collapsed,
  profile,
  accounts,
  downloading,
  version,
  onSwitch,
  onSignOut,
  onReleaseNotes,
}: AccountMenuProps) {
  const others = accounts.filter(
    (account) => !isSamePlayer(account.uuid, profile.uuid),
  );
  const handsOver = downloading && others.length > 0;
  const waitHint = i18n._(SWITCH_WAITS);
  const versionLabel = version
    ? t({ message: `v${version}`, comment: "The launcher's version" })
    : null;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <SidebarItem
          icon={
            <PlayerHead
              skinUrl={profile.skinUrl}
              className="size-8 rounded-xs"
            />
          }
          label={profile.name}
          collapsed={collapsed}
          trailing={<ChevronsUpDown className="mr-1 size-4 shrink-0" />}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start" className="min-w-52">
        {others.map((account) => (
          <Blocked
            key={account.uuid}
            reason={downloading ? waitHint : null}
            side="right"
          >
            <DropdownMenuItem onSelect={() => onSwitch(account.uuid)}>
              <PlayerHead
                skinUrl={account.skinUrl}
                className="size-4 rounded-[2px]"
              />
              <span className="truncate">{account.name}</span>
            </DropdownMenuItem>
          </Blocked>
        ))}
        {others.length > 0 && <DropdownMenuSeparator />}
        <Blocked reason={handsOver ? waitHint : null} side="right">
          <DropdownMenuItem onSelect={onSignOut}>
            <LogOut />
            {t`Sign out`}
          </DropdownMenuItem>
        </Blocked>
        {version && (
          <>
            <DropdownMenuSeparator />
            {onReleaseNotes ? (
              <DropdownMenuItem
                aria-label={t`Release notes of version ${version}`}
                className="text-muted-foreground focus:text-foreground justify-center py-1 text-[0.625rem] tabular-nums"
                onSelect={onReleaseNotes}
              >
                {versionLabel}
              </DropdownMenuItem>
            ) : (
              <p className="text-muted-foreground py-1 text-center text-[0.625rem] tabular-nums">
                {versionLabel}
              </p>
            )}
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
