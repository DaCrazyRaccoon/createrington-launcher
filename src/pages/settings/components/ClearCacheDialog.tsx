import { formatSize } from "@/lib/contents";
import { WEBVIEW_LATER, type CacheUsage } from "@/lib/troubleshooting";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";

const CACHE_LINES: { name: string; of: (usage: CacheUsage) => number }[] = [
  { name: "What the content sites said about projects", of: (u) => u.projects },
  { name: "The web cache of the window", of: (u) => u.webview },
  { name: "Leftover downloads", of: (u) => u.leftovers },
  { name: "Thumbnails of screenshots and schematics", of: (u) => u.previews },
];

interface ClearCacheDialogProps {
  open: boolean;
  usage: CacheUsage | null;
  onClose: () => void;
  onClear: () => void;
}

export function ClearCacheDialog({
  open,
  usage,
  onClose,
  onClear,
}: ClearCacheDialogProps) {
  return (
    <ConfirmDialog
      open={open}
      title="Clear the cache?"
      description={`The web cache is in use by the window, so it ${WEBVIEW_LATER}.`}
      confirmLabel="Clear"
      tone="destructive"
      onClose={onClose}
      onConfirm={onClear}
    >
      {usage && (
        <ul className="flex flex-col gap-1 text-[13px]">
          {CACHE_LINES.map(({ name, of }) => (
            <li key={name} className="flex justify-between gap-4">
              <span>{name}</span>
              <span className="text-muted-foreground tabular-nums">
                {formatSize(of(usage))}
              </span>
            </li>
          ))}
        </ul>
      )}
    </ConfirmDialog>
  );
}
