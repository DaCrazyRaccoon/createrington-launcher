import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import { CURSEFORGE_NEEDS_KEY, CURSEFORGE_UNAVAILABLE } from "@/lib/curseforge";
import { Notice } from "@/components/ui/notice";

interface CurseforgeUnavailableProps {
  onOpenSettings: () => void;
}

export function CurseforgeUnavailable({
  onOpenSettings,
}: CurseforgeUnavailableProps) {
  return (
    <Notice
      title={i18n._(CURSEFORGE_UNAVAILABLE)}
      text={i18n._(CURSEFORGE_NEEDS_KEY)}
    >
      <Button variant="outline" size="sm" onClick={onOpenSettings}>
        {t`Open Settings`}
      </Button>
    </Notice>
  );
}
