import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@createrington/ui";
import { ChevronsUpDown, LogOut } from "lucide-react";
import { isSamePlayer, type Account, type Profile } from "@/lib/auth";
import { Hint } from "@/components/ui/hint";
import { PlayerHead } from "@/components/player-head";
import { SidebarItem } from "@/screens/components/sidebar/SidebarItem";

const SWITCH_WAITS = "Wait for the downloads to finish";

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
          <Hint
            key={account.uuid}
            text={SWITCH_WAITS}
            side="right"
            when={() => downloading}
          >
            <DropdownMenuItem
              aria-disabled={downloading}
              className="aria-disabled:cursor-default aria-disabled:opacity-50"
              onSelect={(event) => {
                if (downloading) event.preventDefault();
                else onSwitch(account.uuid);
              }}
            >
              <PlayerHead
                skinUrl={account.skinUrl}
                className="size-4 rounded-[2px]"
              />
              <span className="truncate">{account.name}</span>
            </DropdownMenuItem>
          </Hint>
        ))}
        {others.length > 0 && <DropdownMenuSeparator />}
        <Hint text={SWITCH_WAITS} side="right" when={() => handsOver}>
          <DropdownMenuItem
            aria-disabled={handsOver}
            className="aria-disabled:cursor-default aria-disabled:opacity-50"
            onSelect={(event) => {
              if (handsOver) event.preventDefault();
              else onSignOut();
            }}
          >
            <LogOut />
            Sign out
          </DropdownMenuItem>
        </Hint>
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
