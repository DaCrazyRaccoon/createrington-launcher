import { useCallback, useMemo, useRef, useState, type ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { Button } from "@createrington/ui";
import { FileUp, Plus } from "lucide-react";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentUpdates } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { MainAction } from "@/hooks/use-main-action";
import {
  contentKey,
  detailProjectOf,
  isManual,
  isReplaceable,
  KIND_OF_FOLDER,
  kindsLabel,
  matches,
  PACK_FOLDERS,
  type ContentRow,
  type PackFolder,
} from "@/lib/contents";
import { isCutOff } from "@/lib/cut-off";
import { failureText } from "@/lib/failure";
import {
  AddContentDialog,
  type DroppedFiles,
} from "@/pages/modpack/contents/components/add-content-dialog";
import { useFileDrop } from "@/hooks/use-file-drop";
import { ContentDetailDialog } from "@/pages/modpack/contents/components/content-detail-dialog";
import { ContentTable } from "@/pages/modpack/contents/components/content-table";
import { DataTableScroller } from "@/components/ui/data-table";
import { DeleteContentDialog } from "@/pages/modpack/contents/components/delete-content-dialog";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { Hint } from "@/components/ui/hint";
import { PagePanel } from "@/components/ui/page-panel";
import { SearchField } from "@/components/ui/search-field";
import { Count } from "@/components/ui/count";
import { ManualDownloadDialog } from "@/pages/modpack/contents/components/manual-download-dialog";
import { Notice } from "@/components/ui/notice";
import { TabbedHeader, TitledPage } from "@/components/page-frame";
import { Tabs, UnderlineTab } from "@/components/ui/tabs";

interface ContentsPageProps {
  instance: string;
  contents: Contents;
  updates: ContentUpdates;
  actions: ContentActions;
  action: Pick<MainAction, "contentLocked" | "joinContent">;
  managed: boolean;
  notice: ReactNode;
  onOpenSettings: () => void;
}

type Kind = "all" | PackFolder;

const TABS: Kind[] = ["all", ...PACK_FOLDERS];

// 57 px is the drawn height of a row with a site pill: with another number the scroll height
// changes while the list scrolls.
const ROW_WINDOW = { rowHeight: 57, headerHeight: 40, overscan: 8 };

function tabLabel(kind: Kind): string {
  return kind === "all"
    ? t({
        message: "All",
        context: "Content kinds tab",
        comment: "Tab: every kind of content",
      })
    : kindsLabel(KIND_OF_FOLDER[kind]);
}

function uncheckedText(error: unknown): string {
  const reason = failureText(error, "");
  return reason
    ? t`Could not check for updates. ${reason}`
    : t`Could not check for updates.`;
}

function ListNotice({
  onRetry,
  children,
}: {
  onRetry: () => void;
  children: string;
}) {
  const text = useRef<HTMLSpanElement>(null);

  return (
    <div
      role="status"
      className="border-border text-muted-foreground flex shrink-0 items-center justify-between gap-4 border-b px-6 py-2 text-[13px]"
    >
      <Hint text={children} side="bottom" when={() => isCutOff(text.current)}>
        <span ref={text} className="min-w-0 truncate">
          {children}
        </span>
      </Hint>
      <Button
        variant="outline"
        size="sm"
        className="shrink-0"
        onClick={onRetry}
      >
        {t`Try again`}
      </Button>
    </div>
  );
}

export function ContentsPage({
  instance,
  contents,
  updates,
  actions,
  action,
  managed,
  notice,
  onOpenSettings,
}: ContentsPageProps) {
  const [tab, setTab] = useState<Kind>("all");
  const [search, setSearch] = useState("");
  const [adding, setAdding] = useState(false);
  const [dropped, setDropped] = useState<DroppedFiles | null>(null);
  const [detail, setDetail] = useState<ContentRow | null>(null);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const blocked = action.contentLocked;
  const { updating, update } = actions;
  const twins = contents.twins;
  const rowKeyOf = useCallback(
    (item: ContentRow) => contentKey(item.path, twins),
    [twins],
  );

  const counts = TABS.map((id) =>
    id === "all"
      ? contents.items.length
      : contents.items.filter((item) => item.folder === id).length,
  );
  const shown = contents.items.filter(
    (item) => (tab === "all" || item.folder === tab) && matches(item, search),
  );
  const takesDrops =
    managed &&
    !contents.loading &&
    !contents.failed &&
    detail === null &&
    actions.deletion === null &&
    actions.manual === null;
  const dragging = useFileDrop(takesDrops, (paths) => {
    setDropped((now) => ({ paths, turn: (now?.turn ?? 0) + 1 }));
    setAdding(true);
  });
  const byPath = useMemo(
    () => new Map(contents.items.map((item) => [item.path, item])),
    [contents.items],
  );

  const openDetail = useCallback((item: ContentRow) => {
    if (detailProjectOf(item)) setDetail(item);
  }, []);

  const detailProject = detail && detailProjectOf(detail);
  const shownDetail =
    detail &&
    (contents.items.find((item) => {
      const project = detailProjectOf(item);
      return (
        project !== null &&
        detailProject !== null &&
        project.source === detailProject.source &&
        project.id === detailProject.id
      );
    }) ??
      detail);

  function changeTab(next: Kind) {
    setTab(next);
    scroller?.scrollTo({ top: 0 });
  }

  function changeSearch(next: string) {
    setSearch(next);
    scroller?.scrollTo({ top: 0 });
  }

  const shownNotice = actions.failure ? (
    <Notice title={actions.failure}>
      <Button variant="outline" size="sm" onClick={actions.dismissFailure}>
        {t`Dismiss`}
      </Button>
    </Notice>
  ) : (
    notice
  );

  return (
    <Tabs value={tab} className="contents" onValueChange={changeTab}>
      <TitledPage
        wraps
        header={
          <TabbedHeader
            title={t`Content`}
            tabs={TABS.map((id, index) => (
              <UnderlineTab key={id} value={id}>
                {tabLabel(id)}
                {!contents.loading && <Count>{counts[index]}</Count>}
              </UnderlineTab>
            ))}
          >
            <SearchField
              value={search}
              label={t`Search content`}
              className="flex-1"
              inputClassName="@min-[830px]:w-55"
              onChange={changeSearch}
            />
            {managed && (
              <Button
                variant="outline"
                size="sm"
                disabled={contents.loading || contents.failed}
                onClick={() => setAdding(true)}
              >
                <Plus />
                {t`Add`}
              </Button>
            )}
          </TabbedHeader>
        }
        notice={shownNotice}
      >
        <PagePanel
          label={t`Content`}
          overlay={
            dragging &&
            !adding && (
              <div className="border-primary bg-background/80 text-foreground pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed">
                <FileUp className="text-primary size-9" />
                <span className="font-medium">{t`Drop to import`}</span>
              </div>
            )
          }
        >
          {contents.stale ? (
            <ListNotice onRetry={contents.retry}>
              {t`Could not refresh the list.`}
            </ListNotice>
          ) : (
            updates.failed &&
            !contents.failed && (
              <ListNotice onRetry={updates.retry}>
                {uncheckedText(updates.error)}
              </ListNotice>
            )
          )}
          <DataTableScroller ref={setScroller}>
            {contents.failed ? (
              <ErrorState error={contents.error} onRetry={contents.retry}>
                {t`Could not load the content.`}
              </ErrorState>
            ) : !contents.loading && contents.items.length === 0 ? (
              <EmptyState>{t`No content yet`}</EmptyState>
            ) : !contents.loading && shown.length === 0 ? (
              <EmptyState>{t`No results`}</EmptyState>
            ) : (
              <ContentTable
                rows={shown}
                loading={contents.loading}
                windowed={{ scroller, ...ROW_WINDOW }}
                rowKeyOf={rowKeyOf}
                updates={updates.byPath}
                actions={actions}
                blocked={blocked}
                managed={managed}
                onOpen={openDetail}
              />
            )}
          </DataTableScroller>
        </PagePanel>
      </TitledPage>
      <DeleteContentDialog
        deletion={actions.deletion}
        itemAt={(path) => byPath.get(path)}
        onToggle={actions.toggleChosen}
        onCancel={actions.cancelDelete}
        onConfirm={actions.confirmDelete}
      />
      <AddContentDialog
        kind={tab === "all" ? "mod" : KIND_OF_FOLDER[tab]}
        open={adding && managed}
        dropped={dropped}
        dragging={dragging}
        onClose={() => {
          setAdding(false);
          setDropped(null);
        }}
        onOpenSettings={() => {
          setAdding(false);
          setDropped(null);
          onOpenSettings();
        }}
      />
      <ContentDetailDialog
        instance={instance}
        item={shownDetail}
        blocked={blocked}
        readOnly={
          !managed || (shownDetail !== null && !isReplaceable(shownDetail))
        }
        installing={shownDetail !== null && updating.has(rowKeyOf(shownDetail))}
        failure={actions.failure}
        refreshKey={contents.items}
        onInstall={(item, file) =>
          update(item, {
            source: file.source,
            fileId: file.id,
            fileName: file.fileName,
            manual: isManual(file),
          })
        }
        onDismissFailure={actions.dismissFailure}
        onClose={() => setDetail(null)}
      />
      <ManualDownloadDialog
        instance={instance}
        plan={actions.manual}
        blocked={blocked}
        onClose={actions.closeManual}
      />
    </Tabs>
  );
}
