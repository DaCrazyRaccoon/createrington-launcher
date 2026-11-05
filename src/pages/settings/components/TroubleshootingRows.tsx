import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
} from "@createrington/ui";
import {
  Check,
  Copy,
  Eraser,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Share2,
} from "lucide-react";
import { formatSize } from "@/lib/contents";
import { openLogFolder } from "@/lib/logs";
import { showFailure, showSaved } from "@/lib/toasts";
import {
  getDiagnostics,
  openDataFolder,
  removeJava,
  shareLauncherLog,
  type CacheUsage,
} from "@/lib/troubleshooting";
import { useCache } from "@/pages/settings/hooks/use-cache";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { useShare } from "@/hooks/use-share";
import { LogShareResult } from "@/components/log-share-result";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Hint } from "@/components/ui/hint";
import { Muted } from "@/components/ui/muted";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const BUSY_HINT = "Not while a game runs or a download is on";
const COPIED_FOR_MS = 2000;
const WEBVIEW_LATER = "goes when the launcher starts next";

const CACHE_LINES: { name: string; of: (usage: CacheUsage) => number }[] = [
  { name: "What the content sites said about projects", of: (u) => u.projects },
  { name: "The web cache of the window", of: (u) => u.webview },
  { name: "Leftover downloads", of: (u) => u.leftovers },
];

interface TroubleshootingRowsProps {
  form: SettingsForm;
  open: boolean;
  busy: boolean;
}

function BusyButton({
  busy,
  working,
  onClick,
  children,
}: {
  busy: boolean;
  working: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Hint text={BUSY_HINT} side="top" when={() => busy}>
      <Button
        variant="outline"
        size="sm"
        className="mb-1 aria-disabled:opacity-50"
        disabled={working}
        aria-disabled={busy || undefined}
        onClick={busy ? undefined : onClick}
      >
        {children}
      </Button>
    </Hint>
  );
}

function CopyDiagnosticsButton() {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => () => clearTimeout(timer.current), []);

  function copy() {
    getDiagnostics()
      .then((text) => navigator.clipboard.writeText(text))
      .then(() => {
        setCopied(true);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(false), COPIED_FOR_MS);
      })
      .catch(showFailure);
  }

  return (
    <Button variant="outline" size="sm" className="mb-1" onClick={copy}>
      {copied ? <Check /> : <Copy />}
      {copied ? "Copied" : "Copy"}
    </Button>
  );
}

export function TroubleshootingRows({
  form,
  open,
  busy,
}: TroubleshootingRowsProps) {
  const cache = useCache(open);
  const share = useShare(shareLauncherLog);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [confirmingReset, setConfirmingReset] = useState(false);
  const [removingJava, setRemovingJava] = useState(false);
  const [resetting, setResetting] = useState(false);
  const usage = cache.usage;
  const total = usage ? usage.projects + usage.webview + usage.leftovers : null;

  function clearCache() {
    cache
      .clear()
      .then(() => showSaved("Cache cleared", `The web cache ${WEBVIEW_LATER}`))
      .catch(showFailure);
  }

  function reinstallJava() {
    setRemovingJava(true);
    removeJava()
      .then(() =>
        showSaved(
          "Java removed",
          "It is downloaded again the next time a modpack starts or installs",
        ),
      )
      .catch(showFailure)
      .finally(() => setRemovingJava(false));
  }

  function resetSettings() {
    setResetting(true);
    form
      .reset()
      .then(() =>
        showSaved(
          "Settings reset",
          "Every launcher setting is back to its default",
        ),
      )
      .catch(showFailure)
      .finally(() => setResetting(false));
  }

  return (
    <>
      <SettingsSection title="Folders">
        <SettingRow name="Log folder" hint="The launcher's own log files">
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={() => openLogFolder().catch(showFailure)}
          >
            <FolderOpen />
            Open folder
          </Button>
        </SettingRow>
        <SettingRow
          name="Data folder"
          hint="Everything the launcher keeps: modpacks, Java, settings and the cache"
        >
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={() => openDataFolder().catch(showFailure)}
          >
            <FolderOpen />
            Open folder
          </Button>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Cache">
        <SettingRow
          name="Clear cache"
          hint={
            usage?.webviewClearing
              ? `What the content sites said about projects, the web cache of the window and leftover downloads. The web cache ${WEBVIEW_LATER}.`
              : "What the content sites said about projects, the web cache of the window and leftover downloads. Modpacks, worlds and settings stay."
          }
        >
          <div className="flex shrink-0 items-center gap-3">
            {total !== null && <Muted>{formatSize(total)}</Muted>}
            <BusyButton
              busy={busy}
              working={usage === null || cache.clearing}
              onClick={() => setConfirmingClear(true)}
            >
              <Eraser />
              Clear cache
            </BusyButton>
          </div>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Bug report">
        <SettingRow
          name="Diagnostic info"
          hint="Launcher version, channel, operating system, Java and the number of modpacks, as text to paste"
        >
          <CopyDiagnosticsButton />
        </SettingRow>
        <SettingRow
          name="Launcher log"
          hint="Uploads the launcher's log to mclo.gs, where anyone with the link can read it"
        >
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            disabled={share.state.status === "sharing"}
            onClick={share.share}
          >
            <Share2 />
            {share.state.status === "sharing" ? "Sharing" : "Share log"}
          </Button>
        </SettingRow>
        <LogShareResult state={share.state} />
      </SettingsSection>
      <SettingsSection title="Java">
        <SettingRow
          name="Reinstall Java"
          hint="Removes the Java the launcher installed for itself. It is downloaded again the next time a modpack starts or installs"
        >
          <BusyButton
            busy={busy}
            working={removingJava}
            onClick={reinstallJava}
          >
            <RefreshCw />
            Reinstall
          </BusyButton>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Reset">
        <SettingRow
          name="Reset all settings"
          hint="Every launcher setting back to its default. Modpacks and their options, your account and your CurseForge key stay"
        >
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            className="mb-1"
            disabled={resetting || !form.stored}
            onClick={() => setConfirmingReset(true)}
          >
            <RotateCcw />
            Reset
          </Button>
        </SettingRow>
      </SettingsSection>
      <AlertDialog open={confirmingClear} onOpenChange={setConfirmingClear}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Clear the cache?</AlertDialogTitle>
            <AlertDialogDescription>
              Modpacks, worlds and settings stay. The web cache is in use by the
              window, so it {WEBVIEW_LATER}.
            </AlertDialogDescription>
          </AlertDialogHeader>
          {usage && (
            <ul className="flex flex-col gap-1 text-[13px]">
              {CACHE_LINES.map(({ name, of }) => (
                <li key={name} className="flex justify-between gap-4">
                  <span>{name}</span>
                  <span className="text-muted-foreground tabular-nums">
                    {formatSize(of(usage))}
                  </span>
                </li>
              ))}
            </ul>
          )}
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction onClick={clearCache}>Clear</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog open={confirmingReset} onOpenChange={setConfirmingReset}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Reset all settings?</AlertDialogTitle>
            <AlertDialogDescription>
              Every setting of the launcher goes back to its default, in every
              section. Modpacks and their options, your account and your
              CurseForge key stay.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction tone="destructive" onClick={resetSettings}>
              Reset
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
