import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { InstanceIcon } from "@/components/instance-icon";
import type { PackItem } from "@/pages/library/components/PackTile";

const ROW_HEIGHT = 48;
const EDGE_PADDING = 24;
const LOADING_ROWS = 6;

const COLUMNS: DataTableColumn<PackItem>[] = [
  {
    key: "name",
    header: "Name",
    width: 220,
    grow: 3,
    render: (item) => (
      <div className="flex min-w-0 items-center gap-3">
        <InstanceIcon modpack={item.modpack} className="size-9 rounded-lg" />
        <div className="flex min-w-0 flex-col leading-tight">
          <span className="keep-descenders truncate font-semibold">
            {item.name}
          </span>
          <span className="text-muted-foreground h-4 truncate text-xs">
            {item.about}
          </span>
        </div>
      </div>
    ),
  },
  {
    key: "version",
    header: "Version",
    width: 130,
    render: (item) =>
      item.game && (
        <span className="text-muted-foreground text-xs">{item.game}</span>
      ),
  },
  {
    key: "status",
    header: "Status",
    width: 140,
    render: (item) => item.status,
  },
  {
    key: "played",
    header: "Last played",
    width: 120,
    render: (item) =>
      item.played && (
        <span className="text-muted-foreground text-xs">{item.played}</span>
      ),
  },
  {
    key: "action",
    header: <span className="sr-only">Actions</span>,
    width: 64,
    grow: 0,
    align: "right",
    cellClassName: "overflow-visible",
    render: (item) => <div className="flex justify-end">{item.action}</div>,
  },
];

function rowClassOf(item: PackItem) {
  return item.onOpen ? undefined : "cursor-default";
}

export function PackTable({ items }: { items: PackItem[] | null }) {
  return (
    <DataTable
      columns={COLUMNS}
      rows={items ?? []}
      loading={items === null}
      loadingRows={LOADING_ROWS}
      rowKey={(item) => item.key}
      rowClassName={rowClassOf}
      rowHeight={ROW_HEIGHT}
      edgePadding={EDGE_PADDING}
      onRowClick={(item) => item.onOpen?.()}
      onRowContextMenu={(item, event) => item.onMenu?.(event)}
    />
  );
}
