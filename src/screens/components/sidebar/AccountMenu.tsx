import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@createrington/ui";
import { ChevronsUpDown, LogOut, Shirt } from "lucide-react";
import { isSamePlayer, type Account, type Profile } from "@/lib/auth";
import { Blocked } from "@/components/ui/blocked";
import { PlayerHead } from "@/components/player-head";
import { SidebarItem } from "@/screens/components/sidebar/SidebarItem";

const SWITCH_WAITS = "Wait for the downloads to finish";

interface AccountMenuProps {
  collapsed: boolean;
  profile: Profile;
  accounts: Account[];
  downloading: boolean;
  version: string | null;
  current: boolean;
  onSkins: () => void;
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
  current,
  onSkins,
  onSwitch,
  onSignOut,
  onReleaseNotes,
}: AccountMenuProps) {
  const others = accounts.filter(
    (account) => !isSamePlayer(account.uuid, profile.uuid),
  );
  const handsOver = downloading && others.length > 0;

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
          current={current}
          collapsed={collapsed}
          trailing={<ChevronsUpDown className="mr-1 size-4 shrink-0" />}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start" className="min-w-52">
        {others.map((account) => (
          <Blocked
            key={account.uuid}
            reason={downloading ? SWITCH_WAITS : null}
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
        <DropdownMenuItem onSelect={onSkins}>
          <Shirt />
          Skins
        </DropdownMenuItem>
        <Blocked reason={handsOver ? SWITCH_WAITS : null} side="right">
          <DropdownMenuItem onSelect={onSignOut}>
            <LogOut />
            Sign out
          </DropdownMenuItem>
        </Blocked>
        {version && (
          <>
            <DropdownMenuSeparator />
            {onReleaseNotes ? (
              <DropdownMenuItem
                aria-label={`Release notes of version ${version}`}
                className="text-muted-foreground focus:text-foreground justify-center py-1 text-[0.625rem] tabular-nums"
                onSelect={onReleaseNotes}
              >
                v{version}
              </DropdownMenuItem>
            ) : (
              <p className="text-muted-foreground py-1 text-center text-[0.625rem] tabular-nums">
                v{version}
              </p>
            )}
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
