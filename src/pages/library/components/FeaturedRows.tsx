import { Button } from "@createrington/ui";
import { ExternalLink } from "lucide-react";
import type { Membership } from "@/lib/auth";
import { openApplyPage } from "@/lib/launcher";
import { gameLine } from "@/lib/loaders";
import type { FeaturedPack } from "@/lib/packs";
import { showFailure } from "@/lib/toasts";
import { EmptyState } from "@/components/ui/empty-state";
import { Installed, Installing } from "@/components/install-status";
import { LoadingRows, ProjectRow } from "@/components/site-search/project-row";

export interface FeaturedFailure {
  slug: string;
  message: string;
}

const LOADING_ROWS = 7;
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
            onClick={() => openApplyPage().catch(showFailure)}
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
  featured: FeaturedPack[] | null;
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
  if (featured === null) return <LoadingRows rows={LOADING_ROWS} wide />;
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
        <ProjectRow
          key={pack.slug}
          iconUrl={pack.iconUrl}
          name={pack.name}
          author={null}
          summary={pack.summary}
          failure={failure?.slug === pack.slug ? failure.message : null}
          middle={gameLine(pack.game)}
          wide
          action={
            pack.instance ? (
              <Installed>In library</Installed>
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
