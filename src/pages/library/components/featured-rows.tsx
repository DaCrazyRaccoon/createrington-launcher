import { Button } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { ExternalLink } from "lucide-react";
import type { Membership } from "@/lib/auth";
import { textMatches } from "@/lib/format";
import { openApplyPage } from "@/lib/launcher";
import { gameLine } from "@/lib/loaders";
import type { FeaturedPack } from "@/lib/packs";
import { showFailure } from "@/components/toasts/show";
import { EmptyState } from "@/components/ui/empty-state";
import { Installed, Installing } from "@/components/install-status";
import { LoadingRows, ProjectRow } from "@/components/site-search/project-row";

export interface FeaturedFailure {
  slug: string;
  message: string;
}

const LOADING_ROWS = 7;
const UNAVAILABLE = msg`Could not load the Createrington modpacks.`;
const MEMBERS_ONLY = msg`Createrington modpacks are for members only.`;
const BANNED = msg`This account is banned from Createrington.`;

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
            {t`Apply to join`}
            <ExternalLink />
          </Button>
        )
      }
    >
      {i18n._(membership === "banned" ? BANNED : MEMBERS_ONLY)}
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
    return <EmptyState>{i18n._(UNAVAILABLE)}</EmptyState>;
  }
  if (featured === null) return <LoadingRows rows={LOADING_ROWS} wide />;
  const shown = featured.filter((pack) => textMatches(search, pack.name));
  if (shown.length === 0) {
    return <EmptyState>{t`No results`}</EmptyState>;
  }
  return (
    <>
      {shown.map((pack) => {
        const name = pack.name;
        return (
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
                <Installed>{t`In library`}</Installed>
              ) : creating === pack.slug ? (
                <Installing />
              ) : (
                <Button
                  variant="outline"
                  size="sm"
                  aria-label={t`Install ${name}`}
                  disabled={creating !== null}
                  onClick={() => onInstall(pack)}
                >
                  {t({
                    message: "Install",
                    comment: "Button: installs the modpack",
                  })}
                </Button>
              )
            }
          />
        );
      })}
    </>
  );
}
