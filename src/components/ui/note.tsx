import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

export type NoteTone = "neutral" | "primary" | "curseforge" | "modrinth";

const NOTE =
  "flex items-center gap-2.5 rounded-lg border px-3 py-2.5 text-[13px]";

const TONES: Record<NoteTone, string> = {
  neutral: "border-border bg-muted/40",
  primary: "border-primary/35 bg-primary/8",
  curseforge: "border-[#f16436]/35 bg-[#f16436]/8",
  modrinth: "border-[#1bd96a]/35 bg-[#1bd96a]/8",
};

interface NoteProps extends ComponentProps<"div"> {
  tone: NoteTone;
}

export function Note({ tone, className, ...props }: NoteProps) {
  return <div className={cn(NOTE, TONES[tone], className)} {...props} />;
}
