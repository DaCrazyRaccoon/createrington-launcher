import { t } from "@lingui/core/macro";
import { Spinner } from "@createrington/ui";
import { Check } from "lucide-react";
import { Muted } from "@/components/ui/muted";

export function Installed({ children }: { children: string }) {
  return (
    <Muted>
      <Check className="text-success size-3.5" />
      {children}
    </Muted>
  );
}

export function Installing() {
  return (
    <Muted>
      <Spinner className="size-3.5" />
      {t`Installing`}
    </Muted>
  );
}
