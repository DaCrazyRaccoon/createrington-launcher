import type { ReactNode } from "react";
import { cn } from "@createrington/ui";

interface PageFrameProps {
  picture: string;
  dimmed: boolean;
  children: ReactNode;
}

export function PageFrame({ picture, dimmed, children }: PageFrameProps) {
  return (
    <main className="relative flex min-w-0 flex-1 flex-col overflow-hidden text-sm">
      <img
        src={picture}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover"
      />
      <div
        className={cn(
          "absolute inset-0",
          dimmed ? "bg-background/82" : "picture-shade",
        )}
      />
      {children}
    </main>
  );
}

interface TitledPageProps {
  header: ReactNode;
  notice: ReactNode;
  children: ReactNode;
}

export function TitledPage({ header, notice, children }: TitledPageProps) {
  return (
    <>
      <header className="relative flex h-13 shrink-0 items-center px-6">
        {header}
      </header>
      {children}
      <div className="border-border relative flex shrink-0 justify-end border-t px-6 py-4 empty:hidden">
        {notice}
      </div>
    </>
  );
}
