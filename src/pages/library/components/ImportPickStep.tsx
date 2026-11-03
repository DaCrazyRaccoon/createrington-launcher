import {
  Button,
  Checkbox,
  cn,
  DialogDescription,
  DialogTitle,
  Skeleton,
} from "@createrington/ui";
import { ChevronLeft, LoaderCircle } from "lucide-react";
import {
  becomesLine,
  copiedBytes,
  fullGameLine,
  holdingAmount,
  holdingLine,
  isPresent,
  KIND_LABELS,
  OTHER_LAUNCHERS,
  packLine,
  summaryLine,
  type FoundInstance,
  type ImportHolding,
} from "@/lib/importing";
import { ContentIcon } from "@/components/content-tiles";
import { Notice } from "@/components/ui/notice";
import { RowLabel } from "@/components/ui/row";
import {
  DialogBottom as Footer,
  DialogTop as Header,
} from "@/pages/modpack/contents/components/content-dialog";
import type { Importing } from "@/pages/library/hooks/use-import";

const KIND_ROWS = 12;

function launcherLabel(found: FoundInstance): string {
  return OTHER_LAUNCHERS.find(({ id }) => id === found.launcher)?.label ?? "";
}

function KindRow({
  holding,
  found,
  importing,
}: {
  holding: ImportHolding;
  found: FoundInstance;
  importing: Importing;
}) {
  const present = isPresent(holding);
  const amount = holdingAmount(holding, importing.sizes);
  const label = KIND_LABELS[holding.kind];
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
          {holdingLine(holding, found.launcher)}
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
  const holdings = importing.holdings;
  const copiesOnly = found.createrington !== null;
  const bytes = copiedBytes(importing.sizes, importing.ticked);
  return (
    <>
      <Header>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Back to the instances"
          className="text-muted-foreground -ml-2.5"
          disabled={importing.starting}
          onClick={importing.back}
        >
          <ChevronLeft className="size-[18px]" />
        </Button>
        <DialogTitle className="ml-1 truncate text-base font-semibold">
          Import {found.name}
        </DialogTitle>
        <DialogDescription className="sr-only">
          Pick what comes along from the {launcherLabel(found)}
        </DialogDescription>
      </Header>
      <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-5 py-4">
        <div className="border-border bg-muted/40 flex items-center gap-3 rounded-lg border p-3">
          <ContentIcon sources={[found.iconUrl]} className="size-9" />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="flex min-w-0 items-center gap-2 leading-[18px]">
              <span className="truncate font-medium">{found.name}</span>
              <span className="text-muted-foreground shrink-0 text-xs">
                {launcherLabel(found)}
              </span>
            </span>
            <span className="text-muted-foreground truncate text-xs leading-4">
              {packLine(found)} · {fullGameLine(found)}
            </span>
          </div>
        </div>
        <p className="text-muted-foreground text-[13px] leading-5">
          {becomesLine(found, !copiesOnly)}
        </p>
        <div
          role="group"
          aria-label="What comes along"
          className="grid grid-cols-2 gap-x-4 gap-y-1"
        >
          {holdings === null ? (
            <LoadingKinds />
          ) : (
            holdings.map((holding) => (
              <KindRow
                key={holding.kind}
                holding={holding}
                found={found}
                importing={importing}
              />
            ))
          )}
        </div>
      </div>
      {importing.failure && (
        <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
          <Notice title={importing.failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={importing.dismissFailure}
            >
              Dismiss
            </Button>
          </Notice>
        </div>
      )}
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {holdings === null
            ? ""
            : summaryLine(bytes, importing.ticked.size, copiesOnly)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button
          size="sm"
          className="w-20"
          disabled={holdings === null || importing.starting}
          onClick={importing.start}
        >
          {importing.starting ? (
            <LoaderCircle className="animate-spin" />
          ) : (
            "Import"
          )}
        </Button>
      </Footer>
    </>
  );
}
