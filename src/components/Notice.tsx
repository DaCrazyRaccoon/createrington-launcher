import type { ReactNode } from "react";
import { TriangleAlert } from "lucide-react";

interface NoticeProps {
  title: string;
  children?: ReactNode;
}

export function Notice({ title, children }: NoticeProps) {
  return (
    <section className="bg-card border-border flex w-100 shrink-0 flex-col gap-3 rounded-xl border p-4 shadow-xl">
      <div className="flex items-start gap-2.5">
        <TriangleAlert className="text-destructive mt-0.5 size-[18px] shrink-0" />
        <p className="min-w-0 font-semibold">{title}</p>
      </div>
      {children && (
        <div className="flex flex-wrap items-center gap-2.5 pb-1">
          {children}
        </div>
      )}
    </section>
  );
}
