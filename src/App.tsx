import { MainScreen } from "./components/MainScreen";
import { SignInScreen } from "./components/SignInScreen";
import { useLauncherInfo } from "./hooks/use-launcher-info";
import { useLauncherUpdate } from "./hooks/use-launcher-update";
import { useSession } from "./hooks/use-session";

function App() {
  const session = useSession();
  const info = useLauncherInfo();
  const update = useLauncherUpdate();

  if (session.view.status !== "signed-in") {
    return <SignInScreen session={session} info={info} update={update} />;
  }
  return (
    <MainScreen
      profile={session.view.profile}
      session={session}
      info={info}
      update={update}
    />
  );
}

export default App;
