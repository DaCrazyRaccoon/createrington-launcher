import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Button, Spinner } from "@createrington/ui";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import type { Session } from "@/hooks/use-session";
import { useSignInStep } from "@/screens/hooks/use-sign-in-step";
import type { LauncherInfo } from "@/lib/launcher";
import { loadingLine, type LoadingStep } from "@/lib/loading";
import { Gate } from "@/screens/gate";
import { LoadingBar } from "@/screens/components/loading-bar";

const SIGN_IN_HINT = msg`Sign in with the Microsoft account you play Minecraft with.`;
const BROWSER_HINT = msg`Continue in your browser.`;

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
    waiting ? i18n._(BROWSER_HINT) : step ? loadingLine(step) : null,
  );

  return (
    <Gate info={info} update={update} loading={loading}>
      {loading && <LoadingBar step={step} />}

      {waiting && (
        <>
          <p className="text-foreground/85 flex items-center gap-2.5 text-[15px] leading-relaxed">
            <Spinner className="size-4 shrink-0" />
            {i18n._(BROWSER_HINT)}
          </p>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={session.cancelSignIn}
          >
            {t`Cancel`}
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
              {i18n._(SIGN_IN_HINT)}
            </p>
          )}
          <Button
            className="mb-1 h-12 w-full gap-3 text-base"
            onClick={session.signIn}
          >
            <MicrosoftMark />
            {t`Sign in with Microsoft`}
          </Button>
          {view.error?.kind === "app-unavailable" && (
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              onClick={session.restore}
            >
              {t`Try again`}
            </Button>
          )}
        </>
      )}
    </Gate>
  );
}
