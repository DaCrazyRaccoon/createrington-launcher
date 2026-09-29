import { useEffect, useState } from "react";
import { Button } from "@createrington/ui";
import { getLauncherInfo, type LauncherInfo } from "./lib/launcher";

function App() {
  const [info, setInfo] = useState<LauncherInfo | null>(null);

  useEffect(() => {
    getLauncherInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, []);

  return (
    <main className="bg-background text-foreground flex h-full flex-col items-center justify-center gap-6">
      <h1 className="text-3xl font-semibold tracking-tight">Createrington</h1>
      <Button size="lg" disabled>
        Play
      </Button>
      <p className="text-muted-foreground text-xs">
        {info
          ? `v${info.version} · ${info.channel} · ${info.apiBaseUrl}`
          : "Not running inside the launcher shell"}
      </p>
    </main>
  );
}

export default App;
