import { useCallback, useState } from "react";
import {
  MainScreen,
  type PendingJoin,
  type PendingRun,
} from "@/screens/MainScreen";
import { RequiredUpdateScreen } from "@/screens/RequiredUpdateScreen";
import { SignInScreen } from "@/screens/SignInScreen";
import { useInstances } from "@/hooks/use-instances";
import { useLauncherInfo } from "@/hooks/use-launcher-info";
import { useLauncherUpdate } from "@/hooks/use-launcher-update";
import { useSession } from "@/hooks/use-session";

function App() {
  const session = useSession();
  const info = useLauncherInfo();
  const update = useLauncherUpdate();
  const [mainReady, setMainReady] = useState(false);
  const [pendingJoin, setPendingJoin] = useState<PendingJoin | null>(null);
  const [pendingRun, setPendingRun] = useState<PendingRun | null>(null);
  const profile =
    session.view.status === "signed-in" ? session.view.profile : null;
  const instances = useInstances(profile !== null);
  const clearPendingRun = useCallback(() => setPendingRun(null), []);

  if (update.required) {
    return <RequiredUpdateScreen info={info} update={update} />;
  }
  if (instances.failed) throw new Error("the instances could not be listed");

  return (
    <>
      {!(profile && mainReady) && (
        <SignInScreen session={session} info={info} update={update} />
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
          onReady={setMainReady}
          pendingJoin={pendingJoin}
          pendingRun={pendingRun}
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
