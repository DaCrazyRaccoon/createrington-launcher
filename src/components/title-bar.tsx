import type { ComponentProps, ReactNode } from "react";
import { cn } from "@createrington/ui";
import { ArrowLeft, ArrowRight, Copy, Minus, Square, X } from "lucide-react";
import icon from "../../src-tauri/icons/icon.png";
import type { Navigation } from "@/hooks/use-navigation";
import { useWindowMaximized } from "@/hooks/use-window-maximized";
import {
  closeWindow,
  minimizeWindow,
  toggleMaximizeWindow,
} from "@/lib/window";

interface TitleBarProps {
  navigation?: Navigation;
  children?: ReactNode;
}

interface BarButtonProps extends ComponentProps<"button"> {
  label: string;
}

function ArrowButton({ label, className, ...props }: BarButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      className={cn(
        "text-muted-foreground hover:text-foreground grid size-7 place-items-center rounded-md hover:bg-hover focus-ring-inset disabled:pointer-events-none disabled:opacity-35 [&_svg]:size-4",
        className,
      )}
      {...props}
    />
  );
}

function WindowButton({ label, className, ...props }: BarButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      className={cn(
        "text-muted-foreground hover:text-foreground grid h-9 w-11.5 place-items-center hover:bg-hover focus-ring-inset [&_svg]:size-3.5",
        className,
      )}
      {...props}
    />
  );
}

export function TitleBar({ navigation, children }: TitleBarProps) {
  const maximized = useWindowMaximized();

  return (
    <header
      data-title-bar
      data-tauri-drag-region
      className="bg-sidebar border-border pointer-events-auto relative z-60 flex h-(--title-bar-height) shrink-0 items-center border-b text-xs"
    >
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
        <span className="pointer-events-none truncate">
          Createrington Launcher
        </span>
      </div>
      {navigation && (
        <div className="flex items-center gap-0.5">
          <ArrowButton
            label="Back"
            disabled={!navigation.canGoBack}
            onClick={navigation.back}
          >
            <ArrowLeft />
          </ArrowButton>
          <ArrowButton
            label="Forward"
            disabled={!navigation.canGoForward}
            onClick={navigation.forward}
          >
            <ArrowRight />
          </ArrowButton>
        </div>
      )}
      <div data-tauri-drag-region className="flex-1 self-stretch" />
      {children && (
        <>
          {children}
          <span className="bg-border mr-1 ml-2 h-4 w-px" />
        </>
      )}
      <div className="flex">
        <WindowButton
          label="Minimise"
          onClick={() => minimizeWindow().catch(() => undefined)}
        >
          <Minus />
        </WindowButton>
        <WindowButton
          label={maximized ? "Restore" : "Maximise"}
          onClick={() => toggleMaximizeWindow().catch(() => undefined)}
        >
          {maximized ? <Copy /> : <Square />}
        </WindowButton>
        <WindowButton
          label="Close"
          className="hover:bg-red-600 hover:text-white"
          onClick={() => closeWindow().catch(() => undefined)}
        >
          <X />
        </WindowButton>
      </div>
    </header>
  );
}
