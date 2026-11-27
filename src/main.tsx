import React from "react";
import ReactDOM from "react-dom/client";
import App from "@/App";
import { Announcer } from "@/components/announcer";
import { ErrorBoundary } from "@/components/error-boundary";
import { Toasts } from "@/components/toasts/toasts";
import { guardAgainstBrowser } from "@/lib/browserGuard";
import { chooseFrame, followWindowFrame } from "@/lib/frame";
import { followKeyboardFocus } from "@/lib/keyboardFocus";
import { chooseMotion, followSystemMotion } from "@/lib/motion";
import { getLauncherSettings } from "@/lib/settings";
import { chooseTheme, followSystemTheme } from "@/lib/theme";
import { logUncaught } from "@/lib/uiLog";
import { followCloseRequests } from "@/lib/window";
import "@/index.css";

logUncaught();
if (import.meta.env.PROD) guardAgainstBrowser();
followKeyboardFocus();
followSystemMotion();
followSystemTheme();
followWindowFrame();
followCloseRequests();
getLauncherSettings()
  .then(({ reduceMotion, theme, systemWindowFrame }) => {
    chooseMotion(reduceMotion);
    chooseTheme(theme);
    chooseFrame(systemWindowFrame);
  })
  .catch(() => undefined);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
    <Toasts />
    <Announcer />
  </React.StrictMode>,
);
