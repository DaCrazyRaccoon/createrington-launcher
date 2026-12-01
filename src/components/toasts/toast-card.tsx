import type { ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { cn } from "@createrington/ui";
import {
  CircleArrowUp,
  CircleCheck,
  CircleX,
  type LucideIcon,
} from "lucide-react";
import { CloseButton } from "@/components/ui/close-button";

const TONES: Record<ToastTone, { icon: LucideIcon; className: string }> = {
  success: { icon: CircleCheck, className: "text-success" },
  destructive: { icon: CircleX, className: "text-destructive" },
  update: { icon: CircleArrowUp, className: "text-primary" },
};

export type ToastTone = "success" | "destructive" | "update";

interface ToastCardProps {
  tone: ToastTone;
  children: ReactNode;
  onClose: () => void;
}

export function ToastCard({ tone, children, onClose }: ToastCardProps) {
  const { icon: Icon, className } = TONES[tone];
  return (
    <div className="bg-card border-border flex w-89 items-center gap-3 rounded-lg border py-2.5 pr-2 pl-3.5 text-sm shadow-lg">
      <Icon className={cn("size-[18px] shrink-0", className)} />
      {children}
      <CloseButton label={t`Close`} className="mr-1.5" onClick={onClose} />
    </div>
  );
}
