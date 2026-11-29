import { Component, type ErrorInfo, type ReactNode } from "react";
import { Button } from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import { openLogFolder } from "@/lib/logs";
import { showFailure } from "@/components/toasts/show";
import { logError } from "@/lib/uiLog";
import { TitleBar } from "@/components/title-bar/title-bar";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  failed: boolean;
}

export class ErrorBoundary extends Component<
  ErrorBoundaryProps,
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { failed: false };

  static getDerivedStateFromError(): ErrorBoundaryState {
    return { failed: true };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    const components = info.componentStack
      ? `\nComponent stack:${info.componentStack}`
      : "";
    logError("error", "render", error, components);
  }

  render() {
    if (!this.state.failed) return this.props.children;

    return (
      <div className="bg-background text-foreground flex h-full flex-col">
        <TitleBar />
        <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-4 text-sm">
          <p>The launcher ran into a problem. Close it and open it again.</p>
          <Button
            variant="outline"
            size="sm"
            onClick={() => openLogFolder().catch(showFailure)}
          >
            <FolderOpen />
            Open the log folder
          </Button>
        </div>
      </div>
    );
  }
}
