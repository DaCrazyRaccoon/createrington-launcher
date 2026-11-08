import { Button } from "@createrington/ui";
import { ExternalLink } from "lucide-react";
import type { Membership } from "@/lib/auth";
import { openApplyPage } from "@/lib/launcher";
import { gameLine } from "@/lib/library";
import type { FeaturedPack } from "@/lib/packs";
import { EmptyState } from "@/components/ui/empty-state";
import {
  InLibrary,
  Installing,
  LoadingRows,
  PackRow,
} from "@/pages/library/components/PackRow";
import type { FeaturedEntry } from "@/pages/library/hooks/use-library";

export interface FeaturedFailure {
  slug: string;
  message: string;
}

const UNAVAILABLE = "The Createrington modpacks cannot be loaded right now";
const MEMBERS_ONLY = "The Createrington modpacks are for members.";
const BANNED = "This player is banned from Createrington.";

function MembersOnly({ membership }: { membership: Membership }) {
  return (
    <EmptyState
      action={
        membership === "not-a-member" && (
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={() => openApplyPage().catch(() => undefined)}
          >
            Apply to join
            <ExternalLink />
          </Button>
        )
      }
    >
      {membership === "banned" ? BANNED : MEMBERS_ONLY}
    </EmptyState>
  );
}

export function FeaturedRows({
  featured,
  failed,
  membership,
  search,
  creating,
  failure,
  onInstall,
}: {
  featured: FeaturedEntry[] | null;
  failed: boolean;
  membership: Membership;
  search: string;
  creating: string | null;
  failure: FeaturedFailure | null;
  onInstall: (pack: FeaturedPack) => void;
}) {
  if (membership === "not-a-member" || membership === "banned") {
    return <MembersOnly membership={membership} />;
  }
  if (failed) {
    return <EmptyState>{UNAVAILABLE}</EmptyState>;
  }
  if (featured === null) return <LoadingRows />;
  const wanted = search.trim().toLocaleLowerCase();
  const shown = featured.filter(
    (pack) => wanted === "" || pack.name.toLocaleLowerCase().includes(wanted),
  );
  if (shown.length === 0) {
    return <EmptyState>Nothing matches.</EmptyState>;
  }
  return (
    <>
      {shown.map((pack) => (
        <PackRow
          key={pack.slug}
          iconUrl={pack.iconUrl}
          name={pack.name}
          author={null}
          summary={
            failure?.slug === pack.slug ? (
              <span className="text-destructive">{failure.message}</span>
            ) : (
              pack.summary
            )
          }
          middle={gameLine(pack.game)}
          action={
            pack.instance ? (
              <InLibrary />
            ) : creating === pack.slug ? (
              <Installing />
            ) : (
              <Button
                variant="outline"
                size="sm"
                aria-label={`Install ${pack.name}`}
                disabled={creating !== null}
                onClick={() => onInstall(pack)}
              >
                Install
              </Button>
            )
          }
        />
      ))}
    </>
  );
}
