import { useState } from "react";
import { MainScreen } from "./components/MainScreen";
import { SignInScreen } from "./components/SignInScreen";
import { useLauncherInfo } from "./hooks/use-launcher-info";
import { useLauncherUpdate } from "./hooks/use-launcher-update";
import { useSession } from "./hooks/use-session";

function App() {
  const session = useSession();
  const info = useLauncherInfo();
  const update = useLauncherUpdate();
  const [mainReady, setMainReady] = useState(false);
  const profile =
    session.view.status === "signed-in" ? session.view.profile : null;

  return (
    <>
      {!(profile && mainReady) && (
        <SignInScreen session={session} info={info} update={update} />
      )}
      {profile && (
        <MainScreen
          profile={profile}
          session={session}
          info={info}
          update={update}
          onReady={setMainReady}
        />
      )}
    </>
  );
}

export default App;
