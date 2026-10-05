import { useState, type ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
} from "@createrington/ui";
import { Share2, Trash2, Wrench } from "lucide-react";
import type { LogShare } from "../hooks/use-log-share";
import type { MainAction } from "../hooks/use-main-action";
import type { Memory } from "../hooks/use-memory";
import type { Modpack } from "../lib/modpack";
import { LogShareResult } from "./LogShareResult";

const MB_PER_GB = 1024;

interface OptionsPageProps {
  modpack: Modpack;
  action: MainAction;
  memory: Memory;
  share: LogShare;
  onWorkStarted: () => void;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4 first:border-t-0 first:pt-0">
      <h2 className="text-muted-foreground text-xs font-semibold tracking-wider uppercase">
        {title}
      </h2>
      {children}
    </section>
  );
}

interface RowProps {
  name: string;
  hint: string;
  children: ReactNode;
}

function Row({ name, hint, children }: RowProps) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div>
        <p className="font-medium">{name}</p>
        <p className="text-muted-foreground max-w-[46ch] text-xs">{hint}</p>
      </div>
      {children}
    </div>
  );
}

export function OptionsPage({
  modpack,
  action,
  memory,
  share,
  onWorkStarted,
}: OptionsPageProps) {
  const setting = memory.setting;
  const sharing = share.state.status === "sharing";
  const [confirmingRemoval, setConfirmingRemoval] = useState(false);

  function handleRepair() {
    onWorkStarted();
    action.repair();
  }

  function handleRemove() {
    onWorkStarted();
    action.remove();
  }

  return (
    <section
      aria-label="Options"
      className="bg-card border-border relative min-h-0 flex-1 overflow-y-auto border-t"
    >
      <div className="flex max-w-175 flex-col gap-5 px-6 py-5">
        {setting && (
          <Section title="Game">
            <label className="flex items-center justify-between gap-4 font-medium">
              Memory
              <span className="flex items-center gap-2.5 font-normal">
                <input
                  type="range"
                  className="accent-primary w-40"
                  min={setting.minMb}
                  max={setting.maxMb}
                  step={setting.stepMb}
                  value={setting.memoryMb}
                  disabled={action.playing}
                  onChange={(event) => memory.move(Number(event.target.value))}
                  onPointerUp={(event) =>
                    memory.choose(Number(event.currentTarget.value))
                  }
                  onKeyUp={(event) =>
                    memory.choose(Number(event.currentTarget.value))
                  }
                />
                <span className="w-12 text-right tabular-nums">
                  {setting.memoryMb / MB_PER_GB} GB
                </span>
              </span>
            </label>
          </Section>
        )}

        <Section title="Files">
          <Row
            name="Repair"
            hint="Checks every game file and downloads the damaged ones again"
          >
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={action.busy}
              onClick={handleRepair}
            >
              <Wrench />
              Repair
            </Button>
          </Row>
          <Row
            name="Game log"
            hint="Uploads the log of your last game to mclo.gs, where anyone with the link can read it"
          >
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={sharing}
              onClick={share.share}
            >
              <Share2 />
              {sharing ? "Sharing" : "Share log"}
            </Button>
          </Row>
          <LogShareResult state={share.state} />
        </Section>

        <Section title="Remove">
          <Row
            name="Remove"
            hint="Deletes the modpack with your worlds and settings"
          >
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={action.busy}
              onClick={() => setConfirmingRemoval(true)}
            >
              <Trash2 />
              Remove
            </Button>
          </Row>
        </Section>
      </div>

      <AlertDialog open={confirmingRemoval} onOpenChange={setConfirmingRemoval}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Remove {modpack.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              This deletes the game folder of the modpack for good: its mods,
              your worlds, settings, screenshots and maps. Java and Minecraft
              stay installed.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={handleRemove}>
              Remove
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
