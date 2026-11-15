import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@createrington/ui";
import { formatSize } from "@/lib/contents";
import { WEBVIEW_LATER, type CacheUsage } from "@/lib/troubleshooting";
import { AlertDialogContent } from "@/components/ui/dialog";

const CACHE_LINES: { name: string; of: (usage: CacheUsage) => number }[] = [
  { name: "What the content sites said about projects", of: (u) => u.projects },
  { name: "The web cache of the window", of: (u) => u.webview },
  { name: "Leftover downloads", of: (u) => u.leftovers },
  { name: "Thumbnails of screenshots and schematics", of: (u) => u.previews },
];

interface ClearCacheDialogProps {
  open: boolean;
  usage: CacheUsage | null;
  onOpenChange: (open: boolean) => void;
  onClear: () => void;
}

export function ClearCacheDialog({
  open,
  usage,
  onOpenChange,
  onClear,
}: ClearCacheDialogProps) {
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Clear the cache?</AlertDialogTitle>
          <AlertDialogDescription>
            The web cache is in use by the window, so it {WEBVIEW_LATER}.
          </AlertDialogDescription>
        </AlertDialogHeader>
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
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction onClick={onClear}>Clear</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
