import { useState } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogTitle,
} from "@createrington/ui";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { ProjectDetails } from "@/lib/contents";
import { pictureUrl } from "@/lib/richText";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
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
  const [last, setLast] = useState(shown);
  if (shown !== null && shown !== last) setLast(shown);
  const index = shown ?? last;
  if (index === null || !pictures[index]) return null;
  const several = pictures.length > 1;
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
          Picture {index + 1} of {pictures.length}
        </DialogTitle>
        <DialogDescription className="sr-only">
          A picture of the project at full size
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
              aria-label="Previous picture"
              className="absolute top-1/2 left-2 -translate-y-1/2"
              onClick={() => move(-1)}
            >
              <ChevronLeft />
            </Button>
            <Button
              tone="secondary"
              size="icon-sm"
              aria-label="Next picture"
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
          {gallery.map((source, index) => (
            <button
              key={source}
              type="button"
              aria-label={`Show picture ${index + 1} of ${gallery.length}`}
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
          ))}
        </div>
      )}
      <PictureDialog pictures={gallery} shown={picture} onShow={setPicture} />
    </>
  );
}
