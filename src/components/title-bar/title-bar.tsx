import type { ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { cn } from "@createrington/ui";
import { ArrowLeft, ArrowRight, Copy, Minus, Square, X } from "lucide-react";
import icon from "../../../src-tauri/icons/icon.png";
import type { Navigation } from "@/hooks/use-navigation";
import { Translating } from "@/components/title-bar/translating";
import { useSystemFrame } from "@/components/title-bar/use-system-frame";
import { useWindowMaximized } from "@/components/title-bar/use-window-maximized";
import {
  closeWindow,
  minimizeWindow,
  toggleMaximizeWindow,
} from "@/lib/window";
import { IconButton } from "@/components/ui/icon-button";

interface TitleBarProps {
  title?: string;
  navigation?: Navigation;
  children?: ReactNode;
}

const ARROW_BUTTON = "size-7";
const WINDOW_BUTTON = "h-9 w-11.5 rounded-none [&_svg]:size-3.5";

const LAUNCHER = "Createrington Launcher";

export function TitleBar({
  title = LAUNCHER,
  navigation,
  children,
}: TitleBarProps) {
  const maximized = useWindowMaximized();
  const own = !useSystemFrame();
  if (!own && !navigation && !children) return null;

  return (
    <header
      data-title-bar
      data-tauri-drag-region={own || undefined}
      className="bg-sidebar border-border pointer-events-auto relative z-60 flex h-(--title-bar-height) shrink-0 items-center border-b text-xs"
    >
      {own ? (
        <div
          data-tauri-drag-region
          className="text-muted-foreground flex min-w-0 items-center gap-2 pr-2.5 pl-3"
        >
          <img
            src={icon}
            alt=""
            draggable={false}
            className="pointer-events-none size-4"
          />
          <span className="pointer-events-none truncate">{title}</span>
        </div>
      ) : (
        <div className="w-2" />
      )}
      {navigation && (
        <div className="flex items-center gap-0.5">
          <IconButton
            label={t`Back`}
            className={ARROW_BUTTON}
            disabled={!navigation.canGoBack}
            onClick={navigation.back}
          >
            <ArrowLeft />
          </IconButton>
          <IconButton
            label={t`Forward`}
            className={ARROW_BUTTON}
            disabled={!navigation.canGoForward}
            onClick={navigation.forward}
          >
            <ArrowRight />
          </IconButton>
        </div>
      )}
      <div
        data-tauri-drag-region={own || undefined}
        className="flex-1 self-stretch"
      />
      {__TRANSLATE__ && <Translating />}
      {children && (
        <>
          {children}
          {own ? (
            <span className="bg-border mr-1 ml-2 h-4 w-px" />
          ) : (
            <div className="w-2" />
          )}
        </>
      )}
      {own && (
        <div className="flex">
          <IconButton
            label={t`Minimize`}
            className={WINDOW_BUTTON}
            onClick={() => minimizeWindow().catch(() => undefined)}
          >
            <Minus />
          </IconButton>
          <IconButton
            label={
              maximized
                ? t({
                    message: "Restore",
                    comment:
                      "Title bar button: brings the maximized window back to its size",
                  })
                : t`Maximize`
            }
            className={WINDOW_BUTTON}
            onClick={() => toggleMaximizeWindow().catch(() => undefined)}
          >
            {maximized ? <Copy /> : <Square />}
          </IconButton>
          <IconButton
            label={t`Close`}
            className={cn(WINDOW_BUTTON, "hover:bg-red-600 hover:text-white")}
            onClick={() => closeWindow().catch(() => undefined)}
          >
            <X />
          </IconButton>
        </div>
      )}
    </header>
  );
}
