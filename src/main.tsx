import React from "react";
import ReactDOM from "react-dom/client";
import App from "@/App";
import { ErrorBoundary } from "@/components/error-boundary";
import { Toasts } from "@/components/toasts";
import { guardAgainstBrowser } from "@/lib/browserGuard";
import { followSystemMotion } from "@/lib/motion";
import "@/index.css";

if (import.meta.env.PROD) guardAgainstBrowser();
followSystemMotion();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
    <Toasts />
  </React.StrictMode>,
);
