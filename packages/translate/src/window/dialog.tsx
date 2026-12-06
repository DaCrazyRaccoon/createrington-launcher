import type { ReactNode } from "react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";

interface WindowDialogProps {
  open: boolean;
  title: string;
  description: ReactNode;
  /** The lines under the description. */
  children?: ReactNode;
  buttons: ReactNode;
  onClose: () => void;
}

/** One line of a dialog's list: an icon and what it says. */
export function DialogLine({ children }: { children: ReactNode }) {
  return (
    <li className="flex items-start gap-2 [&_svg]:mt-0.5 [&_svg]:size-4 [&_svg]:shrink-0">
      {children}
    </li>
  );
}

/** A dialog of the translate window. It takes the focus itself when it opens, never its close button. */
export function WindowDialog({
  open,
  title,
  description,
  children,
  buttons,
  onClose,
}: WindowDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(now) => {
        if (!now) onClose();
      }}
    >
      <DialogContent
        className="max-w-[calc(100%-2rem)] sm:max-w-md"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          if (event.target instanceof HTMLElement) event.target.focus();
        }}
      >
        <DialogHeader className="text-left">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>{description}</DialogDescription>
        </DialogHeader>
        {children && (
          <ul className="flex flex-col gap-1.5 text-[13px]">{children}</ul>
        )}
        <DialogFooter className="flex-row flex-wrap justify-end">
          {buttons}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
