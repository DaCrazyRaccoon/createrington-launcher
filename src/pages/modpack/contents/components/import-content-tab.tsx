import { t } from "@lingui/core/macro";
import { Button, cn, Spinner } from "@createrington/ui";
import { Check, FileUp, Plus } from "lucide-react";
import { KIND_OF_FOLDER, kindLabel } from "@/lib/contents";
import { sizeLabel } from "@/lib/format";
import {
  importSummary,
  nameInFolder,
  type ImportFile,
} from "@/lib/content-import";
import { ContentIcon, SitePill } from "@/components/content-tiles";
import { DialogBottom, DialogNotice } from "@/components/ui/dialog";
import { Hint } from "@/components/ui/hint";
import { ListRow } from "@/components/ui/list-row";
import { Muted } from "@/components/ui/muted";
import { Notice } from "@/components/ui/notice";
import { Pill } from "@/components/ui/pill";
import type { ContentImport } from "@/pages/modpack/contents/hooks/use-content-import";

const ROW = "grid-cols-[minmax(0,1fr)_auto] gap-3 px-5";

const NOT_CONTENT: ReadonlySet<ImportFile["verdict"]> = new Set([
  "modpack",
  "unsupported",
  "unreadable",
]);

function Verdict({ file }: { file: ImportFile }) {
  switch (file.verdict) {
    case "add": {
      const replaced = file.replaces ? nameInFolder(file.replaces) : null;
      return (
        <span className="flex flex-col items-end text-[13px] whitespace-nowrap">
          <span>{kindLabel(KIND_OF_FOLDER[file.folder])}</span>
          {replaced && (
            <span className="text-muted-foreground max-w-64 truncate text-xs">
              {t`Replaces ${replaced}`}
            </span>
          )}
        </span>
      );
    }
    case "installed":
      return (
        <Muted>
          <Check className="text-success size-3.5" />
          {t`Installed`}
        </Muted>
      );
    case "in-modpack":
      return <Muted>{t`In modpack`}</Muted>;
    case "twice": {
      const twin = file.of;
      return (
        <Muted>
          <span className="max-w-64 truncate">{t`Same as ${twin}`}</span>
        </Muted>
      );
    }
    case "modpack":
      return <Muted>{t`Modpack, import it in the Library`}</Muted>;
    case "unsupported":
      return <Muted>{t`Unsupported`}</Muted>;
    case "unreadable":
      return <Muted>{t`Unreadable`}</Muted>;
  }
}

function FileRow({ file }: { file: ImportFile }) {
  const project = file.project;
  return (
    <ListRow className={ROW}>
      <div
        className={cn(
          "flex min-w-0 items-center gap-3",
          file.verdict !== "add" && "opacity-60",
        )}
      >
        <ContentIcon
          key={project?.iconUrl ?? ""}
          sources={[project?.iconUrl ?? null]}
          className="size-9"
        />
        <div className="flex min-w-0 flex-col">
          <span className="truncate leading-[18px] font-medium">
            {file.title}
          </span>
          <span className="text-muted-foreground flex h-5 min-w-0 items-center gap-1.5 text-xs">
            {project ? (
              <SitePill site={project.source} />
            ) : (
              !NOT_CONTENT.has(file.verdict) && (
                <Pill tone="primary">
                  {t({
                    message: "Custom",
                    context: "Content origin",
                    comment:
                      "The player added this content, the modpack did not bring it",
                  })}
                </Pill>
              )
            )}
            <span className="truncate">
              {[file.version, file.fileName, sizeLabel(file.size)]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </span>
        </div>
      </div>
      <Verdict file={file} />
    </ListRow>
  );
}

function DropZone({
  dragging,
  reading,
  onChoose,
}: {
  dragging: boolean;
  reading: boolean;
  onChoose: () => void;
}) {
  return (
    <div
      className={cn(
        "text-muted-foreground m-4 flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed text-center",
        dragging ? "border-primary bg-primary/5" : "border-border",
      )}
    >
      {reading ? <Spinner className="size-9" /> : <FileUp className="size-9" />}
      <span className="text-foreground font-medium">
        {t`Drop mods, resource packs or shaders here`}
      </span>
      <span className="text-[13px]">{t`.jar and .zip files`}</span>
      <Button
        variant="outline"
        size="sm"
        className="mt-2"
        disabled={reading}
        onClick={onChoose}
      >
        {t`Browse`}
      </Button>
    </div>
  );
}

export function ImportContentTab({
  importing,
  dragging,
  blocked,
  onClose,
}: {
  importing: ContentImport;
  dragging: boolean;
  blocked: boolean;
  onClose: () => void;
}) {
  const files = importing.files;
  return (
    <>
      {files && files.length > 0 ? (
        <div
          className={cn(
            "border-border relative min-h-0 flex-1 overflow-y-auto border-t",
            importing.reading && "opacity-60",
          )}
        >
          {files.map((file) => (
            <FileRow key={file.path} file={file} />
          ))}
          <div className="flex justify-center px-5 py-4">
            <Button
              variant="ghost"
              size="sm"
              disabled={importing.reading || importing.adding}
              onClick={importing.choose}
            >
              <Plus />
              {t`Add more`}
            </Button>
          </div>
          {dragging && (
            <div className="border-primary bg-primary/5 text-foreground pointer-events-none absolute inset-2 flex items-center justify-center rounded-lg border border-dashed font-medium">
              {t`Drop to add more`}
            </div>
          )}
        </div>
      ) : (
        <div className="border-border flex min-h-0 flex-1 flex-col border-t">
          <DropZone
            dragging={dragging}
            reading={importing.reading}
            onChoose={importing.choose}
          />
        </div>
      )}
      {importing.failure && (
        <DialogNotice>
          <Notice title={importing.failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={importing.dismissFailure}
            >
              {t`Dismiss`}
            </Button>
          </Notice>
        </DialogNotice>
      )}
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {importSummary(files)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        <Hint
          text={t`Close the game to import`}
          side="top"
          when={() => blocked}
        >
          <span>
            <Button
              size="sm"
              className="w-20"
              disabled={!importing.canAdd || importing.adding || blocked}
              onClick={importing.add}
            >
              {importing.adding ? <Spinner /> : t`Import`}
            </Button>
          </span>
        </Hint>
      </DialogBottom>
    </>
  );
}
