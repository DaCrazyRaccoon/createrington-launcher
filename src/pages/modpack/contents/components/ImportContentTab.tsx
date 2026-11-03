import { Button, cn } from "@createrington/ui";
import { Check, FileUp, LoaderCircle, Plus } from "lucide-react";
import { formatSize, type PackFolder } from "@/lib/contents";
import {
  importSummary,
  nameInFolder,
  type ImportFile,
} from "@/lib/contentImport";
import { ContentIcon, SitePill } from "@/components/content-tiles";
import { Hint } from "@/components/ui/hint";
import { ListRow } from "@/components/ui/list-row";
import { Notice } from "@/components/ui/notice";
import {
  DialogBottom as Footer,
  Muted,
} from "@/pages/modpack/contents/components/content-dialog";
import type { ContentImport } from "@/pages/modpack/contents/hooks/use-content-import";

const ROW = "grid-cols-[minmax(0,1fr)_auto] gap-3 px-5";

const FOLDER_LABELS: Record<PackFolder, string> = {
  mods: "Mod",
  resourcepacks: "Resource pack",
  shaderpacks: "Shader",
};

const NOT_CONTENT: ReadonlySet<ImportFile["verdict"]> = new Set([
  "modpack",
  "unsupported",
  "unreadable",
]);

const BLOCKED_HINT = "Files can be added while the game is closed";

function Verdict({ file }: { file: ImportFile }) {
  switch (file.verdict) {
    case "add":
      return (
        <span className="flex flex-col items-end text-[13px] whitespace-nowrap">
          <span>{FOLDER_LABELS[file.folder]}</span>
          {file.replaces && (
            <span className="text-muted-foreground max-w-64 truncate text-xs">
              Replaces {nameInFolder(file.replaces)}
            </span>
          )}
        </span>
      );
    case "installed":
      return (
        <Muted>
          <Check className="text-success size-3.5" />
          Installed
        </Muted>
      );
    case "in-modpack":
      return <Muted>In modpack</Muted>;
    case "twice":
      return (
        <Muted>
          <span className="max-w-64 truncate">Same as {file.of}</span>
        </Muted>
      );
    case "modpack":
      return <Muted>A modpack, add it from the Library</Muted>;
    case "unsupported":
      return <Muted>Not a mod, resource pack or shader</Muted>;
    case "unreadable":
      return <Muted>Could not be read</Muted>;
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
          <span className="text-muted-foreground flex h-4 min-w-0 items-center gap-1.5 text-xs">
            {project ? (
              <SitePill site={project.source} />
            ) : (
              !NOT_CONTENT.has(file.verdict) && (
                <span className="border-primary/30 bg-primary/15 text-primary shrink-0 rounded-full border px-1.5 text-[10px] leading-4 font-medium">
                  Custom
                </span>
              )
            )}
            <span className="truncate">
              {[file.version, file.fileName, formatSize(file.size)]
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
      {reading ? (
        <LoaderCircle className="size-9 animate-spin" />
      ) : (
        <FileUp className="size-9" />
      )}
      <span className="text-foreground font-medium">
        Drop mods, resource packs or shaders here
      </span>
      <span className="text-[13px]">.jar and .zip files, several at once</span>
      <Button
        variant="outline"
        size="sm"
        className="mt-2"
        disabled={reading}
        onClick={onChoose}
      >
        Choose files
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
              Choose more files
            </Button>
          </div>
          {dragging && (
            <div className="border-primary bg-primary/5 text-foreground pointer-events-none absolute inset-2 flex items-center justify-center rounded-lg border border-dashed font-medium">
              Drop to add these files too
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
        <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
          <Notice title={importing.failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={importing.dismissFailure}
            >
              Dismiss
            </Button>
          </Notice>
        </div>
      )}
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs tabular-nums">
          {importSummary(files)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Hint text={BLOCKED_HINT} side="top" when={() => blocked}>
          <span>
            <Button
              size="sm"
              className="w-17"
              disabled={!importing.canAdd || importing.adding || blocked}
              onClick={importing.add}
            >
              {importing.adding ? (
                <LoaderCircle className="animate-spin" />
              ) : (
                "Add"
              )}
            </Button>
          </span>
        </Hint>
      </Footer>
    </>
  );
}
