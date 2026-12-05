import { t } from "@lingui/core/macro";
import { useCallback, useState } from "react";
import { MainScreen } from "@/screens/main-screen";
import type { Pending } from "@/screens/hooks/use-pending-requests";
import { InstancesFailedScreen } from "@/screens/instances-failed-screen";
import { RequiredUpdateScreen } from "@/screens/required-update-screen";
import { SignInScreen } from "@/screens/sign-in-screen";
import { UpdatingScreen } from "@/screens/updating-screen";
import { useInstances } from "@/hooks/use-instances";
import { useLaunchRequest } from "@/hooks/use-launch-request";
import { useLauncherInfo } from "@/hooks/use-launcher-info";
import { useLauncherUpdate } from "@/hooks/use-launcher-update";
import { useSession } from "@/hooks/use-session";
import { isGameRunning } from "@/lib/game";
import { markMainRendered } from "@/lib/perf";
import { showFailure } from "@/components/toasts/show";
import { screenOf } from "@/lib/update";
import { showWindow } from "@/lib/window";

function App() {
  const session = useSession();
  const info = useLauncherInfo();
  const update = useLauncherUpdate();
  const [mainReady, setMainReady] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const profile =
    session.view.status === "signed-in" ? session.view.profile : null;
  const instances = useInstances(profile !== null);
  const markReady = useCallback((ready: boolean) => {
    if (ready) markMainRendered();
    setMainReady(ready);
  }, []);
  const forget = useCallback(
    (done: Pending) => setPending((now) => (now === done ? null : now)),
    [],
  );

  function openFor(request: Pending | null, instance: string) {
    setPending(request);
    return instances.pick(instance).then((found) => {
      if (!found && request) forget(request);
      return found !== null;
    });
  }

  useLaunchRequest({
    ready: profile !== null && instances.picked !== null,
    needsPlayer: session.view.status === "signed-out" || update.required,
    onLaunch: (request) => {
      void isGameRunning(request.instance)
        .catch(() => false)
        .then((running) => {
          if (running) return;
          const launch: Pending = { kind: "launch", ...request };
          return openFor(launch, request.instance).then((found) => {
            if (found) return;
            showFailure({
              kind: "unknown-instance",
              message: t`That instance is no longer installed.`,
            });
            showWindow().catch(() => undefined);
          });
        });
    },
  });

  const screen = screenOf(update);
  if (screen?.kind === "required") {
    return <RequiredUpdateScreen info={info} update={update} />;
  }
  if (instances.failure) {
    return (
      <InstancesFailedScreen
        info={info}
        update={update}
        failure={instances.failure}
        onRetry={instances.retry}
      />
    );
  }

  return (
    <>
      {screen?.kind === "updating" ? (
        <UpdatingScreen
          info={info}
          update={update}
          version={screen.version}
          progress={screen.progress}
        />
      ) : (
        (!(profile && mainReady) || screen !== null) && (
          <SignInScreen session={session} info={info} update={update} />
        )
      )}
      {profile && instances.picked && (
        <MainScreen
          instance={instances.picked}
          startsInLibrary={instances.startsInLibrary}
          profile={profile}
          session={session}
          info={info}
          update={update}
          onInstanceRemoved={instances.reload}
          onInstanceDescribed={instances.refresh}
          onReady={markReady}
          pending={pending}
          onPendingDone={forget}
          onOpenElsewhere={(instance, intent) =>
            openFor(
              intent === "open" ? null : { kind: "run", instance, intent },
              instance,
            )
          }
          onJoinElsewhere={(instance, server) =>
            void openFor({ kind: "join", instance, server }, instance)
          }
        />
      )}
    </>
  );
}

export default App;
