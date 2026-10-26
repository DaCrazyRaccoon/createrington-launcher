import type { ReactNode } from "react";
import { cn } from "@createrington/ui";

interface PageFrameProps {
  picture: string;
  dimmed: boolean;
  view: string;
  children: ReactNode;
}

const SHADE =
  "absolute inset-0 transition-opacity duration-200 motion-reduce:transition-none";

export function PageFrame({ picture, dimmed, view, children }: PageFrameProps) {
  return (
    <main className="relative flex min-w-0 flex-1 flex-col overflow-hidden text-sm">
      <img
        src={picture}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover"
      />
      <div className={cn(SHADE, "picture-shade", dimmed && "opacity-0")} />
      <div className={cn(SHADE, "bg-background/82", !dimmed && "opacity-0")} />
      <div
        key={view}
        className="animate-in fade-in relative flex min-h-0 flex-1 flex-col motion-reduce:animate-none"
      >
        {children}
      </div>
    </main>
  );
}

interface TitledPageProps {
  header: ReactNode;
  notice: ReactNode;
  wraps?: boolean;
  children: ReactNode;
}

export function TitledPage({
  header,
  notice,
  wraps = false,
  children,
}: TitledPageProps) {
  return (
    <>
      <header
        className={cn(
          "relative flex shrink-0 items-center px-6",
          wraps ? "@container min-h-13 flex-wrap" : "h-13",
        )}
      >
        {header}
      </header>
      {children}
      <div className="border-border relative flex shrink-0 justify-end border-t px-6 py-4 empty:hidden">
        {notice}
      </div>
    </>
  );
}
