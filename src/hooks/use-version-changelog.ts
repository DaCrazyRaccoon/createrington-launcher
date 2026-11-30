import { useCallback, useState } from "react";
import {
  getContentChangelog,
  type ContentFile,
  type ProjectSource,
} from "@/lib/contents";
import { failureText } from "@/lib/failure";

export interface Changelog {
  file: ContentFile;
  text: string | null;
  loading: boolean;
  failure: string | null;
}

export interface VersionChangelog {
  changelog: Changelog | null;
  open: (file: ContentFile) => void;
  close: () => void;
}

const ASKED_FOR_CHANGELOGS: ProjectSource[] = ["curseforge"];
const UNKNOWN_FAILURE = "Could not load the changelog.";

export function useVersionChangelog(): VersionChangelog {
  const [changelog, setChangelog] = useState<Changelog | null>(null);

  const open = useCallback((file: ContentFile) => {
    if (
      file.changelog !== null ||
      !ASKED_FOR_CHANGELOGS.includes(file.source)
    ) {
      setChangelog({
        file,
        text: file.changelog,
        loading: false,
        failure: null,
      });
      return;
    }
    setChangelog({ file, text: null, loading: true, failure: null });
    getContentChangelog(file.source, file.projectId, file.id)
      .then((text) => {
        setChangelog((now) =>
          now?.file.id === file.id ? { ...now, text, loading: false } : now,
        );
      })
      .catch((error: unknown) => {
        setChangelog((now) =>
          now?.file.id === file.id
            ? {
                ...now,
                loading: false,
                failure: failureText(error, UNKNOWN_FAILURE),
              }
            : now,
        );
      });
  }, []);

  const close = useCallback(() => setChangelog(null), []);

  return { changelog, open, close };
}
