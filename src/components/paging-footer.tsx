import { t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { DialogBottom } from "@/components/ui/dialog";

export function PagingFooter({
  note,
  page,
  pages,
  disabled,
  onGoTo,
}: {
  note: string;
  page: number;
  pages: number | null;
  disabled: boolean;
  onGoTo: (page: number) => void;
}) {
  const isFirst = page === 0;
  const isLast = pages === null || page >= pages - 1;
  return (
    <DialogBottom>
      <p className="text-muted-foreground mr-auto text-xs">{note}</p>
      <Button
        variant="ghost"
        size="sm"
        disabled={isFirst || disabled}
        onClick={() => onGoTo(page - 1)}
      >
        <ChevronLeft />
        {t`Previous`}
      </Button>
      <Button
        variant="ghost"
        size="sm"
        disabled={isLast || disabled}
        onClick={() => onGoTo(page + 1)}
      >
        {t`Next`}
        <ChevronRight />
      </Button>
    </DialogBottom>
  );
}
