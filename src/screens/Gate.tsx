import type { ReactNode } from "react";
import { Button } from "@createrington/ui";
import wordmark from "@/assets/createrington-launcher.png";
import backdrop from "@/assets/sign-in-backdrop.webp";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { channelName, type LauncherInfo } from "@/lib/launcher";
import { openLogFolder } from "@/lib/logs";
import { showFailure } from "@/lib/toasts";
import { TitleBar } from "@/components/title-bar";

interface GateProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
  loading: boolean;
  children: ReactNode;
}

export function Gate({ info, update, loading, children }: GateProps) {
  const { available, required, holding } = update;
  const idle = !available?.installing && !available?.error;
  const offer = required || holding || (loading && idle) ? null : available;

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
                  Version {offer.version} is available
                </span>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={offer.installing}
                  onClick={update.install}
                >
                  {offer.installing ? "Updating" : "Update"}
                </Button>
              </div>
              {offer.error && (
                <p role="alert" className="text-destructive text-xs">
                  {offer.error}
                </p>
              )}
            </div>
          )}
        </div>

        <div className="text-muted-foreground absolute bottom-3 left-14 flex items-center gap-4 text-xs">
          {info && (
            <span>
              v{info.version} · {channelName(info.channel)}
            </span>
          )}
          {!loading && (
            <button
              type="button"
              className="hover:text-foreground underline underline-offset-2"
              onClick={() => openLogFolder().catch(showFailure)}
            >
              Open log folder
            </button>
          )}
        </div>
        <span className="text-foreground/85 absolute right-4 bottom-3 text-xs [text-shadow:0_1px_3px_rgb(0_0_0/0.5)]">
          Screenshot by MindHardt
        </span>
      </main>
    </div>
  );
}
