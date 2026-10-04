import { Badge } from "@createrington/ui";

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
      {version === installed && (
        <Badge
          variant="outline"
          className="border-success/30 bg-success/10 text-success"
        >
          Installed
        </Badge>
      )}
      {version === latest && (
        <Badge
          variant="outline"
          className="border-primary/30 bg-primary/15 text-primary"
        >
          Latest
        </Badge>
      )}
    </>
  );
}
