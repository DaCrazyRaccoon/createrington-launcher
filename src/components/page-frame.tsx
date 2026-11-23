import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import { UnderlineTabsList } from "@/components/ui/tabs";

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

const HEADER_SLOTS = {
  760: {
    tabs: "order-2 h-10 basis-full justify-start @min-[760px]:order-none @min-[760px]:ml-7 @min-[760px]:h-13 @min-[760px]:basis-auto",
    spacer: "hidden flex-1 @min-[760px]:block",
    tools:
      "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[760px]:order-none @min-[760px]:ml-0 @min-[760px]:flex-none",
  },
  830: {
    tabs: "order-2 h-10 basis-full justify-start @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto",
    spacer: "hidden flex-1 @min-[830px]:block",
    tools:
      "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none",
  },
};

interface TabbedHeaderProps {
  title: string;
  tabs: ReactNode;
  oneRowFrom?: keyof typeof HEADER_SLOTS;
  children: ReactNode;
}

export function TabbedHeader({
  title,
  tabs,
  oneRowFrom = 830,
  children,
}: TabbedHeaderProps) {
  const slots = HEADER_SLOTS[oneRowFrom];
  return (
    <>
      <h1 className="text-base font-semibold">{title}</h1>
      <UnderlineTabsList className={slots.tabs}>{tabs}</UnderlineTabsList>
      <div className={slots.spacer} />
      <div className={slots.tools}>{children}</div>
    </>
  );
}
