import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useState } from "react";
import {
  Button,
  Checkbox,
  cn,
  DialogDescription,
  DialogTitle,
  Skeleton,
  Spinner,
} from "@createrington/ui";
import { ChevronLeft } from "lucide-react";
import {
  becomesLine,
  copiedBytes,
  gameOfFound,
  holdingAmount,
  holdingLine,
  IMPORT_KIND_LABELS,
  isPresent,
  OTHER_LAUNCHERS,
  packLine,
  summaryLine,
  type FoundInstance,
  type ImportHolding,
  type OtherLauncher,
} from "@/lib/importing";
import { gameDetails } from "@/lib/loaders";
import { ContentIcon } from "@/components/content-tiles";
import { IconButton } from "@/components/ui/icon-button";
import { DialogBottom, DialogNotice, DialogTop } from "@/components/ui/dialog";
import { SummaryCard } from "@/components/ui/info-card";
import { Notice } from "@/components/ui/notice";
import { RowLabel } from "@/components/ui/row";
import { ExistingInstanceDialog } from "@/pages/library/components/existing-instance-dialog";
import type { Importing } from "@/pages/library/hooks/use-import";

const KIND_ROWS = 12;

function launcherLabel(found: FoundInstance): string {
  const other = OTHER_LAUNCHERS.find(({ id }) => id === found.launcher);
  return other ? i18n._(other.label) : "";
}

function pickWhatComesFrom(launcher: OtherLauncher): string {
  switch (launcher) {
    case "curseforge":
      return t`Pick what comes along from the CurseForge app`;
    case "modrinth":
      return t`Pick what comes along from the Modrinth App`;
    case "prism":
      return t`Pick what comes along from the Prism Launcher`;
  }
}

function KindRow({
  holding,
  importing,
}: {
  holding: ImportHolding;
  importing: Importing;
}) {
  const present = isPresent(holding);
  const amount = holdingAmount(holding, importing.sizes);
  const label = i18n._(IMPORT_KIND_LABELS[holding.kind]);
  return (
    <RowLabel
      disabled={!present}
      className={cn(
        "grid h-[50px] grid-cols-[1rem_minmax(0,1fr)_auto] gap-x-3 pr-2.5 pl-2",
        !present && "opacity-50",
      )}
    >
      <Checkbox
        checked={importing.ticked.has(holding.kind)}
        disabled={!present || importing.starting}
        aria-label={label}
        onCheckedChange={() => importing.toggle(holding.kind)}
      />
      <span className="flex min-w-0 flex-col gap-px">
        <span className="truncate leading-[18px] font-medium">{label}</span>
        <span className="text-muted-foreground truncate text-xs leading-4">
          {holdingLine(holding)}
        </span>
      </span>
      <span className="text-muted-foreground w-16 text-right text-[13px] whitespace-nowrap tabular-nums">
        {amount === null ? <Skeleton className="ml-auto h-3.5 w-11" /> : amount}
      </span>
    </RowLabel>
  );
}

function LoadingKinds() {
  return (
    <>
      {Array.from({ length: KIND_ROWS }, (_, index) => (
        <div
          key={index}
          className="grid h-[50px] grid-cols-[1rem_minmax(0,1fr)] items-center gap-x-3 pl-2"
        >
          <Skeleton className="size-4 rounded" />
          <span className="flex flex-col gap-1.5">
            <Skeleton className="h-3.5 w-36" />
            <Skeleton className="h-3 w-48" />
          </span>
        </div>
      ))}
    </>
  );
}

export function ImportPickStep({
  found,
  importing,
  onClose,
}: {
  found: FoundInstance;
  importing: Importing;
  onClose: () => void;
}) {
  const [asking, setAsking] = useState(false);
  const holdings = importing.holdings;
  const bytes = copiedBytes(importing.sizes, importing.ticked);
  const name = found.name;
  const modpack = packLine(found);
  const game = gameDetails(gameOfFound(found));

  function start(replaces: string | null) {
    setAsking(false);
    importing.start(replaces);
  }
  return (
    <>
      <DialogTop>
        <IconButton
          label={t`Back to the instances`}
          className="-ml-2.5 size-8 [&_svg]:size-[18px]"
          disabled={importing.starting}
          onClick={importing.back}
        >
          <ChevronLeft />
        </IconButton>
        <DialogTitle className="ml-1 truncate text-base font-semibold">
          {t`Import ${name}`}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {pickWhatComesFrom(found.launcher)}
        </DialogDescription>
      </DialogTop>
      <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-5 py-4">
        <SummaryCard
          icon={<ContentIcon sources={[found.iconUrl]} className="size-9" />}
          name={found.name}
          aside={launcherLabel(found)}
          line={<span className="truncate">{t`${modpack} · ${game}`}</span>}
        />
        <p className="text-muted-foreground text-[13px] leading-5">
          {becomesLine(found)}
        </p>
        <div
          role="group"
          aria-label={t`What comes along`}
          className="grid grid-cols-2 gap-x-4 gap-y-1"
        >
          {holdings === null ? (
            <LoadingKinds />
          ) : (
            holdings.map((holding) => (
              <KindRow
                key={holding.kind}
                holding={holding}
                importing={importing}
              />
            ))
          )}
        </div>
      </div>
      {importing.failure && (
        <DialogNotice>
          <Notice title={importing.failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={importing.dismissFailure}
            >
              {t`Dismiss`}
            </Button>
          </Notice>
        </DialogNotice>
      )}
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {holdings === null
            ? ""
            : summaryLine(bytes, importing.ticked.size, !found.installs)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Button
          size="sm"
          className="w-20"
          disabled={holdings === null || importing.starting}
          onClick={() =>
            found.existing.length > 0 ? setAsking(true) : start(null)
          }
        >
          {importing.starting ? (
            <Spinner />
          ) : (
            t({
              message: "Import",
              context: "button",
              comment: "Button: starts the import",
            })
          )}
        </Button>
      </DialogBottom>
      <ExistingInstanceDialog
        found={asking ? found : null}
        onClose={() => setAsking(false)}
        onCopy={() => start(null)}
        onReplace={start}
      />
    </>
  );
}
