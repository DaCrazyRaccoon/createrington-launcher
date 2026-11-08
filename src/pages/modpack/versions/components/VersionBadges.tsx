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
      {version === installed && <Pill tone="success">Installed</Pill>}
      {version === latest && <Pill tone="primary">Latest</Pill>}
    </>
  );
}
