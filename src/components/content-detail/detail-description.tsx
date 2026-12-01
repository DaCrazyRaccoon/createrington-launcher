import { Button, Skeleton } from "@createrington/ui";
import { t } from "@lingui/core/macro";
import type { ContentDetail as Detail } from "@/components/content-detail/use-content-detail";
import type { ProjectSource } from "@/lib/contents";
import { formatOf } from "@/lib/rich-text";
import { RichText } from "@/components/rich-text";
import { Notice } from "@/components/ui/notice";

export function DetailDescription({
  detail,
  site,
}: {
  detail: Detail;
  site: ProjectSource;
}) {
  const details = detail.details;

  return details ? (
    details.description ? (
      <RichText
        source={details.description}
        format={formatOf(site)}
        site={site}
        className="text-foreground/85 max-w-[70ch]"
      />
    ) : (
      <p className="text-muted-foreground">{t`No description`}</p>
    )
  ) : detail.detailsFailure ? (
    <Notice title={detail.detailsFailure}>
      <Button variant="outline" size="sm" onClick={detail.retry}>
        {t`Try again`}
      </Button>
    </Notice>
  ) : (
    <div aria-busy="true" className="flex max-w-[70ch] flex-col gap-2">
      <Skeleton className="h-3.5 w-full" />
      <Skeleton className="h-3.5 w-11/12" />
      <Skeleton className="h-3.5 w-4/5" />
    </div>
  );
}
