import { i18n } from "@lingui/core";
import { I18nProvider } from "@lingui/react";
import { StrictMode } from "react";
import ReactDOM from "react-dom/client";
import { TranslateScreen } from "@/screens/translate-screen";
import { chooseFrame, followWindowFrame } from "@/lib/frame";
import { followKeyboardFocus } from "@/lib/keyboard-focus";
import { loadLanguage } from "@/lib/language";
import { chooseMotion, followSystemMotion } from "@/lib/motion";
import { getLauncherSettings } from "@/lib/settings";
import { chooseTheme, followSystemTheme } from "@/lib/theme";
import { logUncaught } from "@/lib/ui-log";
import "@/translate-window.css";

logUncaught();
const language = loadLanguage();
followKeyboardFocus();
followSystemMotion();
followSystemTheme();
followWindowFrame();
getLauncherSettings()
  .then(({ reduceMotion, theme, systemWindowFrame }) => {
    chooseMotion(reduceMotion);
    chooseTheme(theme);
    chooseFrame(systemWindowFrame);
  })
  .catch(() => undefined);

function show() {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <StrictMode>
      <I18nProvider i18n={i18n}>
        <TranslateScreen />
      </I18nProvider>
    </StrictMode>,
  );
}

if (language) void language.then(show);
else show();
