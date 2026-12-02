import { t } from "@lingui/core/macro";
import type { ReactNode } from "react";
import { Button } from "@createrington/ui";
import wordmark from "@/assets/createrington-launcher.png";
import backdrop from "@/assets/sign-in-backdrop.webp";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { channelName, type LauncherInfo } from "@/lib/launcher";
import { openLogFolder } from "@/lib/logs";
import {
  failureOf,
  isInstalling,
  isSaving,
  offerOf,
  savedLine,
} from "@/lib/update";
import { showFailure } from "@/components/toasts/show";
import { TitleBar } from "@/components/title-bar/title-bar";

interface GateProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
  loading: boolean;
  children: ReactNode;
}

function buildLineOf(info: LauncherInfo): string {
  const version = info.version;
  const channel = channelName(info.channel);
  return t({
    message: `v${version} · ${channel}`,
    comment:
      "Launcher version and release channel, at the bottom of the window",
  });
}

export function Gate({ info, update, loading, children }: GateProps) {
  const offered = offerOf(update);
  const quiet = offered?.state.status === "offered";
  const offer = loading && quiet ? null : offered;
  const installing = isInstalling(offer);
  const saving = isSaving(offer);
  const failure = failureOf(offer);
  const saved = savedLine(offer);
  const offeredVersion = offer?.version ?? "";

  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <main className="bg-background relative min-h-0 flex-1 overflow-hidden">
        <img
          src={backdrop}
          alt=""
          draggable={false}
          className="absolute inset-0 size-full object-cover"
        />
        <img
          src={backdrop}
          alt=""
          draggable={false}
          className="gate-blur absolute inset-0 size-full scale-[1.08] object-cover blur-[22px]"
        />
        <div className="gate-shade absolute inset-0" />

        <div className="absolute inset-y-0 left-14 flex w-68 flex-col items-start justify-center gap-4.5">
          <img
            src={wordmark}
            alt="Createrington Launcher"
            draggable={false}
            className="mb-1 w-65"
          />
          {children}
          {offer && (
            <div className="flex flex-col gap-1.5 pb-1">
              <div className="flex items-center gap-3 text-sm">
                <span className="text-foreground/85">
                  {t`Version ${offeredVersion} is available`}
                </span>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={installing || saving}
                  onClick={update.install}
                >
                  {installing
                    ? t`Updating`
                    : saving
                      ? t`Downloading`
                      : t({
                          message: "Update",
                          comment:
                            "Button: installs the offered launcher update",
                        })}
                </Button>
              </div>
              <div className="min-h-8 text-xs">
                {failure !== null && (
                  <p role="alert" className="text-destructive line-clamp-2">
                    {failure}
                  </p>
                )}
                {saved !== null && (
                  <p
                    role="status"
                    className="text-muted-foreground line-clamp-2 break-words"
                  >
                    {saved}
                  </p>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="text-muted-foreground absolute bottom-3 left-14 flex items-center gap-4 text-xs">
          {info && <span>{buildLineOf(info)}</span>}
          {!loading && (
            <button
              type="button"
              className="hover:text-foreground underline underline-offset-2"
              onClick={() => openLogFolder().catch(showFailure)}
            >
              {t`Open logs`}
            </button>
          )}
        </div>
        <span className="text-foreground/85 absolute right-4 bottom-3 text-xs [text-shadow:0_1px_3px_rgb(0_0_0/0.5)]">
          {t`Screenshot by MindHardt`}
        </span>
      </main>
    </div>
  );
}
