import { useCallback, useState } from "react";
import { MainScreen } from "@/screens/MainScreen";
import type {
  PendingJoin,
  PendingRun,
} from "@/screens/hooks/use-pending-requests";
import { InstancesFailedScreen } from "@/screens/InstancesFailedScreen";
import { RequiredUpdateScreen } from "@/screens/RequiredUpdateScreen";
import { SignInScreen } from "@/screens/SignInScreen";
import { UpdatingScreen } from "@/screens/UpdatingScreen";
import { useInstances } from "@/hooks/use-instances";
import { useLaunchRequest } from "@/hooks/use-launch-request";
import { useLauncherInfo } from "@/hooks/use-launcher-info";
import { useLauncherUpdate } from "@/hooks/use-launcher-update";
import { useSession } from "@/hooks/use-session";
import { isGameRunning } from "@/lib/game";
import { markMainRendered } from "@/lib/perf";
import type { LaunchRequest } from "@/lib/shortcuts";
import { showFailure } from "@/lib/toasts";
import { screenOf } from "@/lib/update";
import { showWindow } from "@/lib/window";

const SHORTCUT_GONE = {
  kind: "unknown-instance",
  message: "That instance is no longer installed.",
};

function App() {
  const session = useSession();
  const info = useLauncherInfo();
  const update = useLauncherUpdate();
  const [mainReady, setMainReady] = useState(false);
  const [pendingJoin, setPendingJoin] = useState<PendingJoin | null>(null);
  const [pendingRun, setPendingRun] = useState<PendingRun | null>(null);
  const [pendingLaunch, setPendingLaunch] = useState<LaunchRequest | null>(
    null,
  );
  const profile =
    session.view.status === "signed-in" ? session.view.profile : null;
  const instances = useInstances(profile !== null);
  const markReady = useCallback((ready: boolean) => {
    if (ready) markMainRendered();
    setMainReady(ready);
  }, []);
  const clearPendingRun = useCallback(() => setPendingRun(null), []);
  const clearPendingLaunch = useCallback(() => setPendingLaunch(null), []);

  useLaunchRequest({
    ready: profile !== null && instances.picked !== null,
    needsPlayer: session.view.status === "signed-out" || update.required,
    onLaunch: (request) => {
      void isGameRunning(request.instance)
        .catch(() => false)
        .then((running) => {
          if (running) return;
          setPendingLaunch(request);
          return instances.pick(request.instance).then((found) => {
            if (found) return;
            setPendingLaunch(null);
            showFailure(SHORTCUT_GONE);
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
          pendingJoin={pendingJoin}
          pendingRun={pendingRun}
          pendingLaunch={pendingLaunch}
          onLaunched={clearPendingLaunch}
          onOpenElsewhere={(instance, intent) => {
            setPendingRun(intent === "open" ? null : { instance, intent });
            return instances.pick(instance).then((found) => {
              if (!found) setPendingRun(null);
              return found !== null;
            });
          }}
          onRan={clearPendingRun}
          onJoinElsewhere={(instance, server) => {
            setPendingJoin({ instance, server });
            void instances.pick(instance).then((found) => {
              if (!found) setPendingJoin(null);
            });
          }}
          onJoined={() => setPendingJoin(null)}
        />
      )}
    </>
  );
}

export default App;
