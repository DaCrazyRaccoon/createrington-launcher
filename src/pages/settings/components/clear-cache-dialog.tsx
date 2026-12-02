import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { sizeLabel } from "@/lib/format";
import { webCacheInUseText, type CacheUsage } from "@/lib/troubleshooting";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";

const CACHE_LINES: {
  key: string;
  name: MessageDescriptor;
  of: (usage: CacheUsage) => number;
}[] = [
  { key: "projects", name: msg`Project data`, of: (u) => u.projects },
  { key: "webview", name: msg`Web cache`, of: (u) => u.webview },
  { key: "leftovers", name: msg`Leftover downloads`, of: (u) => u.leftovers },
  { key: "previews", name: msg`Thumbnails`, of: (u) => u.previews },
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
      title={t`Clear cache?`}
      description={webCacheInUseText()}
      confirmLabel={t({
        message: "Clear",
        comment: "Button: clears the cache",
      })}
      tone="destructive"
      onClose={onClose}
      onConfirm={onClear}
    >
      {usage && (
        <ul className="flex flex-col gap-1 text-[13px]">
          {CACHE_LINES.map(({ key, name, of }) => (
            <li key={key} className="flex justify-between gap-4">
              <span>{i18n._(name)}</span>
              <span className="text-muted-foreground tabular-nums">
                {sizeLabel(of(usage))}
              </span>
            </li>
          ))}
        </ul>
      )}
    </ConfirmDialog>
  );
}
