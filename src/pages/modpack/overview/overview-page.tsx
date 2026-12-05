import type { ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { cn } from "@createrington/ui";
import type { MainAction } from "@/hooks/use-main-action";
import { useToday } from "@/hooks/use-today";
import { statusTone } from "@/lib/library";
import type { Modpack } from "@/lib/modpack";
import { gameDetails } from "@/lib/loaders";
import { playedLabel } from "@/lib/overview";
import { whenLabel } from "@/lib/format";
import { InstanceIcon } from "@/components/instance-icon";
import { StatusDot } from "@/components/status-dot";
import { ActionBar } from "@/pages/modpack/overview/components/action-bar";
import { usePlaytime } from "@/pages/modpack/overview/hooks/use-playtime";

interface OverviewPageProps {
  instance: string;
  modpack: Modpack;
  action: MainAction;
  notice: ReactNode;
}

interface HeadingProps {
  name: string;
  details: string | null;
  large: boolean;
}

interface FactProps {
  label: string;
  children: ReactNode;
}

const MS_PER_SECOND = 1000;

function Heading({ name, details, large }: HeadingProps) {
  return (
    <div className="flex min-w-0 flex-col gap-[3px]">
      <h1
        className={cn(
          "truncate font-semibold",
          large ? "text-[26px] leading-8" : "text-xl leading-[26px]",
        )}
      >
        {name}
      </h1>
      <p className="text-muted-foreground min-h-[18px] truncate text-[13px] leading-[18px]">
        {details}
      </p>
    </div>
  );
}

function Fact({ label, children }: FactProps) {
  return (
    <div className="flex min-w-0 flex-col gap-[3px] px-5 first:pl-0 last:pr-0">
      <dt className="text-muted-foreground text-[11px] leading-[14px] tracking-[0.06em] uppercase">
        {label}
      </dt>
      <dd className="flex items-center gap-1.5 text-[13.5px] leading-[18px] whitespace-nowrap tabular-nums">
        {children}
      </dd>
    </div>
  );
}

export function OverviewPage({
  instance,
  modpack,
  action,
  notice,
}: OverviewPageProps) {
  const playtime = usePlaytime(instance, action.playing);
  const today = useToday();
  const now = new Date(today);
  const details = gameDetails(action.game);
  const version = action.installed ?? action.latest;
  const lastPlayed = playtime?.lastPlayedAt ?? null;

  return (
    <>
      <div className="relative flex min-h-0 flex-1 items-end justify-between gap-6 px-6 pb-5">
        <div className="flex min-w-0 flex-col gap-4">
          {modpack.branded ? (
            <>
              <img
                src={modpack.wordmark}
                alt=""
                draggable={false}
                className="aspect-[1024/284] w-[27vw] max-w-75 min-w-0"
              />
              <Heading name={modpack.name} details={details} large={false} />
            </>
          ) : (
            <div className="flex min-w-0 items-center gap-4">
              <InstanceIcon modpack={modpack} className="size-16 rounded-xl" />
              <Heading name={modpack.name} details={details} large />
            </div>
          )}
          <dl className="divide-border flex h-[35px] items-stretch divide-x">
            {version && (
              <Fact label={t`Version`}>
                {version}
                <StatusDot
                  tone={statusTone(action.action, action.busy, action.behind)}
                />
                <span className="text-muted-foreground">{action.summary}</span>
              </Fact>
            )}
            {lastPlayed !== null && (
              <Fact label={t`Last played`}>
                {whenLabel(new Date(lastPlayed * MS_PER_SECOND), now)}
              </Fact>
            )}
            {playtime && playtime.playedSeconds > 0 && (
              <Fact label={t`Played`}>
                {playedLabel(playtime.playedSeconds)}
              </Fact>
            )}
          </dl>
        </div>
        {notice}
      </div>
      <ActionBar action={action} />
    </>
  );
}
