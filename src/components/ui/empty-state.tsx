import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import { failureText } from "@/lib/failure";
import { RetryButton } from "@/components/ui/retry-button";

interface EmptyStateProps {
  title?: string;
  action?: ReactNode;
  children: ReactNode;
}

export function EmptyState({ title, action, children }: EmptyStateProps) {
  if (title === undefined && action === undefined) {
    return (
      <p className="text-muted-foreground px-4 py-8 text-center">{children}</p>
    );
  }
  return (
    <div
      className={cn(
        "text-muted-foreground flex flex-col items-center px-4 py-8 text-center",
        action ? "gap-3" : "gap-1",
      )}
    >
      {title !== undefined && (
        <p className="text-foreground font-medium">{title}</p>
      )}
      <p>{children}</p>
      {action}
    </div>
  );
}

interface ErrorStateProps {
  error: unknown;
  retryAt?: number | null;
  onRetry: () => void;
  children: string;
}

export function ErrorState({
  error,
  retryAt = null,
  onRetry,
  children,
}: ErrorStateProps) {
  return (
    <div
      role="alert"
      className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center"
    >
      <p>{failureText(error, children)}</p>
      <RetryButton at={retryAt} className="mb-1" onClick={onRetry} />
    </div>
  );
}
