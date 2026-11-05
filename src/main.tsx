import React from "react";
import ReactDOM from "react-dom/client";
import App from "@/App";
import { ErrorBoundary } from "@/components/error-boundary";
import { Toasts } from "@/components/toasts";
import { guardAgainstBrowser } from "@/lib/browserGuard";
import { chooseMotion, followSystemMotion } from "@/lib/motion";
import { getLauncherSettings } from "@/lib/settings";
import { chooseTheme, followSystemTheme } from "@/lib/theme";
import "@/index.css";

if (import.meta.env.PROD) guardAgainstBrowser();
followSystemMotion();
followSystemTheme();
getLauncherSettings()
  .then(({ reduceMotion, theme }) => {
    chooseMotion(reduceMotion);
    chooseTheme(theme);
  })
  .catch(() => undefined);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
    <Toasts />
  </React.StrictMode>,
);
