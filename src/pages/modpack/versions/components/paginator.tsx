import { plural, t } from "@lingui/core/macro";
import {
  cn,
  Pagination,
  PaginationContent,
  PaginationEllipsis,
  PaginationItem,
  PaginationLink,
  PaginationNext,
  PaginationPrevious,
} from "@createrington/ui";
import { pageItems } from "@/lib/paging";

interface PaginatorProps {
  page: number;
  limit: number;
  total: number;
  totalPages: number;
  className?: string;
  onPageChange: (page: number) => void;
}

export function Paginator({
  page,
  limit,
  total,
  totalPages,
  className,
  onPageChange,
}: PaginatorProps) {
  if (totalPages <= 1) {
    if (total === 0) return null;
    return (
      <p className={cn("text-muted-foreground text-xs", className)}>
        {plural(total, {
          one: "Showing # version",
          other: "Showing # versions",
        })}
      </p>
    );
  }

  const start = page * limit + 1;
  const end = Math.min((page + 1) * limit, total);
  const isFirst = page === 0;
  const isLast = page >= totalPages - 1;

  return (
    <div className={cn("flex flex-wrap items-center gap-2", className)}>
      <p className="text-muted-foreground text-xs tabular-nums">
        {plural(total, {
          one: `Showing ${start}-${end} of # version`,
          other: `Showing ${start}-${end} of # versions`,
        })}
      </p>
      <Pagination className="mx-0 ml-auto w-auto">
        <PaginationContent>
          <PaginationItem>
            <PaginationPrevious
              href="#"
              aria-label={t`Go to previous page`}
              aria-disabled={isFirst || undefined}
              tabIndex={isFirst ? -1 : undefined}
              className={cn(isFirst && "pointer-events-none opacity-50")}
              onClick={(event) => {
                event.preventDefault();
                if (!isFirst) onPageChange(page - 1);
              }}
            />
          </PaginationItem>
          {pageItems(page, totalPages).map((item, index) => (
            <PaginationItem key={item === "gap" ? `gap-${index}` : item}>
              {item === "gap" ? (
                <PaginationEllipsis />
              ) : (
                <PaginationLink
                  href="#"
                  isActive={page === item}
                  className="tabular-nums"
                  onClick={(event) => {
                    event.preventDefault();
                    onPageChange(item);
                  }}
                >
                  {item + 1}
                </PaginationLink>
              )}
            </PaginationItem>
          ))}
          <PaginationItem>
            <PaginationNext
              href="#"
              aria-label={t`Go to next page`}
              aria-disabled={isLast || undefined}
              tabIndex={isLast ? -1 : undefined}
              className={cn(isLast && "pointer-events-none opacity-50")}
              onClick={(event) => {
                event.preventDefault();
                if (!isLast) onPageChange(page + 1);
              }}
            />
          </PaginationItem>
        </PaginationContent>
      </Pagination>
    </div>
  );
}
