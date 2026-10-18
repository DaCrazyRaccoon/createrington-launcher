import { useState } from "react";
import { cn } from "@createrington/ui";
import { StillImage } from "@/components/ui/still-image";
import type { Modpack } from "@/lib/modpack";

interface InstanceIconProps {
  modpack: Modpack;
  className?: string;
}

export function InstanceIcon({ modpack, className }: InstanceIconProps) {
  const [failed, setFailed] = useState<string | null>(null);
  const icon = failed === modpack.icon ? modpack.fallbackIcon : modpack.icon;

  return (
    <StillImage
      src={icon}
      alt=""
      draggable={false}
      className={cn("shrink-0 object-contain", className)}
      onError={() => setFailed(modpack.icon)}
    />
  );
}
