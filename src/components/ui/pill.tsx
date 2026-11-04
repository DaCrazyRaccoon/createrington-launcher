import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

export type PillTone =
  "primary" | "success" | "destructive" | "neutral" | "curseforge" | "modrinth";

const PILL =
  "inline-flex h-5 shrink-0 items-center gap-1.5 rounded-full border px-2 text-[11px] leading-none font-medium whitespace-nowrap tabular-nums";

const TONES: Record<PillTone, string> = {
  primary: "border-primary/30 bg-primary/10 text-primary",
  success: "border-success/30 bg-success/10 text-success",
  destructive: "border-destructive/30 bg-destructive/10 text-destructive",
  neutral: "border-border bg-secondary text-muted-foreground",
  curseforge: "border-[#f16436]/30 bg-[#f16436]/10 text-[#f16436]",
  modrinth: "border-[#1bd96a]/30 bg-[#1bd96a]/10 text-[#1bd96a]",
};

interface PillProps extends ComponentProps<"span"> {
  tone: PillTone;
}

export function Pill({ tone, className, ...props }: PillProps) {
  return <span className={cn(PILL, TONES[tone], className)} {...props} />;
}
