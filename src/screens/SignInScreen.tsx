import { Button } from "@createrington/ui";
import { LoaderCircle } from "lucide-react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import type { Session } from "@/hooks/use-session";
import { useSignInStep } from "@/screens/hooks/use-sign-in-step";
import type { LauncherInfo } from "@/lib/launcher";
import { loadingLine, type LoadingStep } from "@/lib/loading";
import { Gate } from "@/screens/Gate";
import { LoadingBar } from "@/screens/components/LoadingBar";

const SIGN_IN_HINT =
  "Sign in with the Microsoft account you play Minecraft with.";
const BROWSER_HINT = "Finish signing in in your browser.";

interface SignInScreenProps {
  session: Session;
  info: LauncherInfo | null;
  update: LauncherUpdate;
}

function MicrosoftMark() {
  return (
    <span className="grid grid-cols-2 gap-0.5">
      <span className="bg-primary-foreground size-[7px]" />
      <span className="bg-primary-foreground size-[7px]" />
      <span className="bg-primary-foreground size-[7px]" />
      <span className="bg-primary-foreground size-[7px]" />
    </span>
  );
}

export function SignInScreen({ session, info, update }: SignInScreenProps) {
  const { view } = session;
  const signInStep = useSignInStep(
    view.status === "loading" || view.status === "waiting",
  );
  const step: LoadingStep | null =
    view.status === "signed-in" ? "modpack" : signInStep;
  const loading = view.status === "loading" || step !== null;
  const waiting = view.status === "waiting" && !loading;
  useProgressAnnouncement(
    waiting ? BROWSER_HINT : step ? loadingLine(step) : null,
  );

  return (
    <Gate info={info} update={update} loading={loading}>
      {loading && <LoadingBar step={step} />}

      {waiting && (
        <>
          <p className="text-foreground/85 flex items-center gap-2.5 text-[15px] leading-relaxed">
            <LoaderCircle className="size-4 shrink-0 animate-spin" />
            {BROWSER_HINT}
          </p>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={session.cancelSignIn}
          >
            Cancel
          </Button>
        </>
      )}

      {view.status === "signed-out" && (
        <>
          {view.error ? (
            <p
              role="alert"
              className="text-destructive text-[15px] leading-relaxed"
            >
              {view.error.message}
            </p>
          ) : (
            <p className="text-foreground/85 text-[15px] leading-relaxed">
              {SIGN_IN_HINT}
            </p>
          )}
          <Button
            className="mb-1 h-12 w-full gap-3 text-base"
            onClick={session.signIn}
          >
            <MicrosoftMark />
            Sign in with Microsoft
          </Button>
          {view.error?.kind === "app-unavailable" && (
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              onClick={session.restore}
            >
              Try again
            </Button>
          )}
        </>
      )}
    </Gate>
  );
}
