import { useState } from "react";
import { t } from "@lingui/core/macro";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogTitle,
} from "@createrington/ui";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { useLastShown } from "@/hooks/use-last-shown";
import type { ProjectDetails } from "@/lib/contents";
import { pictureUrl } from "@/lib/rich-text";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { DialogContent } from "@/components/ui/dialog";

function PictureDialog({
  pictures,
  shown,
  onShow,
}: {
  pictures: string[];
  shown: number | null;
  onShow: (index: number | null) => void;
}) {
  const index = useLastShown(shown);
  if (index === null || !pictures[index]) return null;
  const several = pictures.length > 1;
  const number = index + 1;
  const count = pictures.length;
  const move = (step: number) =>
    onShow((index + step + pictures.length) % pictures.length);

  return (
    <Dialog
      open={shown !== null}
      onOpenChange={(open) => {
        if (!open) onShow(null);
      }}
    >
      <DialogContent
        className="flex w-auto max-w-[calc(100%-6rem)] items-center justify-center gap-0 overflow-hidden rounded-lg border-0 bg-transparent p-0 shadow-none outline-none sm:max-w-[calc(100%-6rem)]"
        onInteractOutside={keepOpenOnTitleBar}
        onKeyDown={(event) => {
          if (!several) return;
          if (event.key === "ArrowRight") move(1);
          if (event.key === "ArrowLeft") move(-1);
        }}
      >
        <DialogTitle className="sr-only">
          {t`Picture ${number} of ${count}`}
        </DialogTitle>
        <DialogDescription className="sr-only">
          {t`A picture of the project at full size`}
        </DialogDescription>
        <img
          src={pictures[index]}
          alt=""
          draggable={false}
          className="block max-h-[80vh] max-w-full object-contain"
        />
        {several && (
          <>
            <Button
              tone="secondary"
              size="icon-sm"
              aria-label={t`Previous picture`}
              className="absolute top-1/2 left-2 -translate-y-1/2"
              onClick={() => move(-1)}
            >
              <ChevronLeft />
            </Button>
            <Button
              tone="secondary"
              size="icon-sm"
              aria-label={t`Next picture`}
              className="absolute top-1/2 right-2 -translate-y-1/2"
              onClick={() => move(1)}
            >
              <ChevronRight />
            </Button>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

export function DetailGallery({ details }: { details: ProjectDetails | null }) {
  const [picture, setPicture] = useState<number | null>(null);
  const gallery =
    details?.gallery
      .map(pictureUrl)
      .filter((picture): picture is string => picture !== null) ?? [];

  return (
    <>
      {gallery.length > 0 && (
        <div className="flex shrink-0 gap-2 overflow-x-auto pb-1">
          {gallery.map((source, index) => {
            const number = index + 1;
            const count = gallery.length;
            return (
              <button
                key={source}
                type="button"
                aria-label={t`Show picture ${number} of ${count}`}
                className="bg-muted h-21 w-37.5 shrink-0 cursor-pointer overflow-hidden rounded-md"
                onClick={() => setPicture(index)}
              >
                <img
                  src={source}
                  alt=""
                  loading="lazy"
                  draggable={false}
                  className="size-full object-cover"
                />
              </button>
            );
          })}
        </div>
      )}
      <PictureDialog pictures={gallery} shown={picture} onShow={setPicture} />
    </>
  );
}
