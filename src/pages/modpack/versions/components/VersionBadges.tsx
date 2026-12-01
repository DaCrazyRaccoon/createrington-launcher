import { t } from "@lingui/core/macro";
import { Pill } from "@/components/ui/pill";

interface VersionBadgesProps {
  version: string;
  installed: string | null;
  latest: string | null;
}

export function VersionBadges({
  version,
  installed,
  latest,
}: VersionBadgesProps) {
  return (
    <>
      {version === installed && <Pill tone="success">{t`Installed`}</Pill>}
      {version === latest && <Pill tone="primary">{t`Latest`}</Pill>}
    </>
  );
}
