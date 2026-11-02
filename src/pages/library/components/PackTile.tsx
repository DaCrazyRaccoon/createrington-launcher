import type { MouseEvent, ReactNode } from "react";
import type { Modpack } from "@/lib/modpack";
import { InstanceIcon } from "@/components/instance-icon";

export interface PackItem {
  key: string;
  name: string;
  modpack: Modpack;
  about: string | null;
  game: string | null;
  played: string | null;
  status: ReactNode;
  action: ReactNode;
  onOpen?: () => void;
  onMenu?: (event: MouseEvent<Element>) => void;
}

export function PackTile({ item }: { item: PackItem }) {
  return (
    <div
      className="group/art relative flex min-w-0 items-center gap-3 rounded-md p-2 transition-colors hover:bg-white/4"
      onContextMenu={item.onMenu}
    >
      {item.onOpen && (
        <button
          type="button"
          aria-label={`Open ${item.name}`}
          className="focus-visible:outline-ring absolute inset-0 z-10 rounded-md focus-visible:outline-2 focus-visible:-outline-offset-2"
          onClick={item.onOpen}
        />
      )}
      <InstanceIcon modpack={item.modpack} className="size-13 rounded-md" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5 leading-tight">
        <p className="truncate text-sm font-semibold">{item.name}</p>
        <p className="text-muted-foreground h-4 truncate text-xs">
          {item.game}
        </p>
        {item.status}
      </div>
      <div className="relative z-20 flex size-8 shrink-0 items-center justify-center">
        {item.action}
      </div>
    </div>
  );
}
