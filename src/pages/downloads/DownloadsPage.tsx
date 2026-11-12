import { useCallback, useMemo, useState, type ReactNode } from "react";
import { Button, Tabs } from "@createrington/ui";
import { Trash2 } from "lucide-react";
import { useInstance } from "@/hooks/use-instance";
import { PagePanel } from "@/components/ui/page-panel";
import { TitledPage } from "@/components/page-frame";
import { SelectionBar } from "@/components/ui/selection-bar";
import { Count } from "@/components/ui/count";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { ActiveTable } from "@/pages/downloads/components/ActiveTable";
import { HistoryTable } from "@/pages/downloads/components/HistoryTable";

type Tab = "progress" | "completed";

const TABS: { id: Tab; label: string }[] = [
  { id: "progress", label: "In progress" },
  { id: "completed", label: "Completed" },
];

const NONE_SELECTED: ReadonlySet<number> = new Set();

interface DownloadsPageProps {
  notice: ReactNode;
}

export function DownloadsPage({ notice }: DownloadsPageProps) {
  const { downloads } = useInstance();
  const [tab, setTab] = useState<Tab>(() =>
    downloads.active.length > 0 ? "progress" : "completed",
  );
  const [selected, setSelected] = useState(NONE_SELECTED);
  const { history, forget } = downloads;
  const chosen = useMemo(
    () =>
      history
        .filter((entry) => selected.has(entry.id))
        .map((entry) => entry.id),
    [history, selected],
  );
  const counts: Record<Tab, number | null> = {
    progress: downloads.active.length,
    completed: downloads.loading ? null : history.length,
  };

  const toggle = useCallback((id: number) => {
    setSelected((now) => {
      const next = new Set(now);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }, []);

  const toggleAll = useCallback(() => {
    setSelected((now) => {
      const every = history.every((entry) => now.has(entry.id));
      return every ? NONE_SELECTED : new Set(history.map((entry) => entry.id));
    });
  }, [history]);

  const forgetThese = useCallback(
    (ids: number[]) => {
      forget(ids);
      setSelected((now) => {
        const next = new Set(now);
        ids.forEach((id) => next.delete(id));
        return next;
      });
    },
    [forget],
  );

  return (
    <Tabs
      value={tab}
      className="contents"
      onValueChange={(next) => setTab(next as Tab)}
    >
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Downloads</h1>
            <UnderlineTabsList className="ml-7">
              {TABS.map(({ id, label }) => (
                <UnderlineTab key={id} value={id}>
                  {label}
                  {counts[id] !== null && <Count>{counts[id]}</Count>}
                </UnderlineTab>
              ))}
            </UnderlineTabsList>
          </>
        }
        notice={notice}
      >
        <PagePanel
          label="Downloads"
          overlay={
            tab === "completed" && (
              <SelectionBar
                count={chosen.length}
                label="Selected downloads"
                onClear={() => setSelected(NONE_SELECTED)}
              >
                <Button
                  variant="outline"
                  tone="destructive"
                  size="sm"
                  className="mb-1"
                  onClick={() => forgetThese(chosen)}
                >
                  <Trash2 />
                  Delete
                </Button>
              </SelectionBar>
            )
          }
        >
          {tab === "progress" ? (
            <ActiveTable
              active={downloads.active}
              onCancel={downloads.cancel}
            />
          ) : (
            <HistoryTable
              downloads={downloads}
              selected={selected}
              chosen={chosen.length}
              onToggle={toggle}
              onToggleAll={toggleAll}
              onForget={forgetThese}
            />
          )}
        </PagePanel>
      </TitledPage>
    </Tabs>
  );
}
