import { Button, TabsList } from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { ArrowUpDown, LayoutGrid, List, type LucideIcon } from "lucide-react";
import type { LibrarySort } from "@/lib/library";
import type { LibraryView } from "@/pages/library/hooks/use-library-view";
import { SegmentTab, Tabs } from "@/components/ui/tabs";
import { Count } from "@/components/ui/count";

export type LibraryFilter = "all" | "updates";

interface LibraryToolbarProps {
  filter: LibraryFilter;
  counts: Record<LibraryFilter, number | null>;
  sort: LibrarySort;
  view: LibraryView;
  onFilter: (filter: LibraryFilter) => void;
  onSort: (sort: LibrarySort) => void;
  onView: (view: LibraryView) => void;
}

const FILTERS: { id: LibraryFilter; label: MessageDescriptor }[] = [
  {
    id: "all",
    label: msg({
      message: "All",
      context: "Instances filter",
      comment: "Filter: every instance",
    }),
  },
  {
    id: "updates",
    label: msg({
      message: "Updates",
      comment: "Filter: instances with an update",
    }),
  },
];

const SORT_LABELS: Record<LibrarySort, MessageDescriptor> = {
  recent: msg`Recently played`,
  name: msg({
    message: "Name",
    context: "Sort order",
    comment: "Sort order: by name",
  }),
};

const VIEWS: { id: LibraryView; label: MessageDescriptor; icon: LucideIcon }[] =
  [
    {
      id: "grid",
      label: msg({ message: "Grid", comment: "View as tiles" }),
      icon: LayoutGrid,
    },
    {
      id: "list",
      label: msg({ message: "List", comment: "View as rows" }),
      icon: List,
    },
  ];

export function LibraryToolbar({
  filter,
  counts,
  sort,
  view,
  onFilter,
  onSort,
  onView,
}: LibraryToolbarProps) {
  return (
    <div className="bg-card sticky top-0 z-30 flex items-center gap-3 px-6 pt-3.5 pb-2.5">
      <Tabs value={filter} className="contents" onValueChange={onFilter}>
        <TabsList aria-label={t`Filter`} className="h-8 p-0.5">
          {FILTERS.map(({ id, label }) => (
            <SegmentTab key={id} value={id}>
              {i18n._(label)}
              {counts[id] !== null && <Count>{counts[id]}</Count>}
            </SegmentTab>
          ))}
        </TabsList>
      </Tabs>
      <div className="flex-1" />
      <Button
        variant="ghost"
        size="sm"
        onClick={() => onSort(sort === "recent" ? "name" : "recent")}
      >
        <ArrowUpDown />
        {i18n._(SORT_LABELS[sort])}
      </Button>
      <Tabs value={view} className="contents" onValueChange={onView}>
        <TabsList aria-label={t`View`} className="h-8 p-0.5">
          {VIEWS.map(({ id, label, icon: Icon }) => (
            <SegmentTab
              key={id}
              value={id}
              aria-label={i18n._(label)}
              className="px-2"
            >
              <Icon />
            </SegmentTab>
          ))}
        </TabsList>
      </Tabs>
    </div>
  );
}
